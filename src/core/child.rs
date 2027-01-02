//! Starts the other two roles and talks to them. They end when this process ends, whatever happens.

use crate::ipc;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::io::{self, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::*;

/// Windows ends every program in this job together with us, even after a crash.
pub struct Job(HANDLE);

impl Job {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let job = CreateJobObjectW(None, None)?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(Self(job))
        }
    }

    pub fn spawn<M: DeserializeOwned + 'static>(
        &self,
        args: &[&str],
        mut each: impl FnMut(M) + Send + 'static,
        gone: impl FnOnce() + Send + 'static,
    ) -> io::Result<Child> {
        let mut process = Command::new(std::env::current_exe()?)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let joined = unsafe { AssignProcessToJobObject(self.0, HANDLE(process.as_raw_handle())) };
        if joined.is_err() {
            // Without the job it could outlive us, and nobody could turn it off
            let _ = process.kill();
            return Err(io::Error::other("the program can't be watched"));
        }
        let (Some(mut input), Some(output)) = (process.stdin.take(), process.stdout.take()) else {
            let _ = process.kill();
            return Err(io::Error::other("no connection to the program"));
        };
        std::thread::spawn(move || {
            ipc::read_all(BufReader::new(output), &mut each);
            gone();
        });
        // Writing can wait forever when the other side hangs, so it never happens on our main thread
        let (lines, queue) = channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for line in queue {
                if input.write_all(&line).and_then(|()| input.flush()).is_err() {
                    return;
                }
            }
        });
        Ok(Child { process, lines })
    }
}

pub struct Child {
    process: std::process::Child,
    lines: Sender<Vec<u8>>,
}

impl Child {
    pub fn send<M: Serialize>(&self, message: &M) {
        let mut line = Vec::new();
        if ipc::send(&mut line, message).is_ok() {
            let _ = self.lines.send(line);
        }
    }

    pub fn id(&self) -> u32 {
        self.process.id()
    }

    /// Ends it at once. Windows removes its windows with it.
    pub fn kill(&mut self) {
        let _ = self.process.kill();
        // So that it has really let go of the screen
        self.exit_code();
    }

    /// After its connection has closed, so this doesn't take long.
    pub fn exit_code(&mut self) -> Option<i32> {
        for _ in 0..20 {
            if let Ok(Some(status)) = self.process.try_wait() {
                return status.code();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        None
    }
}
