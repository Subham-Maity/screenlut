//! The brightness of a built-in screen, which Windows controls itself.

use windows::core::{w, Result, BSTR, PCWSTR};
use windows::Win32::System::Com::*;
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
use windows::Win32::System::Wmi::*;

struct Service(IWbemServices);

impl Service {
    fn connect() -> Result<Self> {
        unsafe {
            // Already done on this thread is fine too
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let none = BSTR::new();
            let service = locator.ConnectServer(
                &BSTR::from("root\\wmi"),
                &none,
                &none,
                &none,
                0,
                &none,
                None,
            )?;
            CoSetProxyBlanket(
                &service,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )?;
            Ok(Self(service))
        }
    }

    fn first(&self, query: &str) -> Option<IWbemClassObject> {
        unsafe {
            let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
            let list = self
                .0
                .ExecQuery(&BSTR::from("WQL"), &BSTR::from(query), flags, None)
                .ok()?;
            let mut row = [None];
            let mut count = 0;
            let _ = list.Next(2000, &mut row, &mut count);
            row[0].take()
        }
    }
}

fn get(object: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { object.Get(name, 0, &mut value, None, None).ok()? };
    Some(value)
}

fn text(value: &VARIANT) -> Option<BSTR> {
    unsafe {
        let inner = &value.Anonymous.Anonymous;
        (inner.vt == VT_BSTR).then(|| (*inner.Anonymous.bstrVal).clone())
    }
}

pub fn brightness() -> Option<i32> {
    let service = Service::connect().ok()?;
    let row =
        service.first("SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE")?;
    i32::try_from(&get(&row, w!("CurrentBrightness"))?).ok()
}

pub fn set_brightness(value: i32) -> bool {
    let set = || -> Option<()> {
        let service = Service::connect().ok()?;
        let row = service.first("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE")?;
        let path = text(&get(&row, w!("__PATH"))?)?;
        unsafe {
            let mut class = None;
            let name = BSTR::from("WmiMonitorBrightnessMethods");
            service
                .0
                .GetObject(
                    &name,
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    Some(&mut class),
                    None,
                )
                .ok()?;
            let (mut input, mut output) = (None, None);
            class?
                .GetMethod(w!("WmiSetBrightness"), 0, &mut input, &mut output)
                .ok()?;
            let input = input?.SpawnInstance(0).ok()?;
            input.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0).ok()?;
            input
                .Put(
                    w!("Brightness"),
                    0,
                    &VARIANT::from(value.clamp(0, 100) as u8),
                    0,
                )
                .ok()?;
            let method = BSTR::from("WmiSetBrightness");
            service
                .0
                .ExecMethod(
                    &path,
                    &method,
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &input,
                    None,
                    None,
                )
                .ok()
        }
    };
    set().is_some()
}
