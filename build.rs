//! Compiles the shaders and puts the icon, the manifest and the locked filters into the exe.

#[allow(dead_code)]
#[path = "src/presets/seal.rs"]
mod seal;

use chacha20poly1305::aead::{rand_core::RngCore, OsRng};
use std::ffi::{c_char, c_void, CString};
use std::path::Path;

#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
extern "system" {
    fn D3DCompile(
        source: *const c_void,
        size: usize,
        name: *const c_char,
        defines: *const c_void,
        include: *const c_void,
        entry: *const c_char,
        target: *const c_char,
        flags1: u32,
        flags2: u32,
        code: *mut *mut Blob,
        errors: *mut *mut Blob,
    ) -> i32;
}

/// The part of ID3DBlob that is needed here.
#[repr(C)]
struct Blob {
    vtable: *const BlobTable,
}

#[repr(C)]
struct BlobTable {
    query: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut Blob) -> u32,
    pointer: unsafe extern "system" fn(*mut Blob) -> *const u8,
    size: unsafe extern "system" fn(*mut Blob) -> usize,
}

unsafe fn take(blob: *mut Blob) -> Vec<u8> {
    if blob.is_null() {
        return Vec::new();
    }
    let table = &*(*blob).vtable;
    let bytes = std::slice::from_raw_parts((table.pointer)(blob), (table.size)(blob)).to_vec();
    (table.release)(blob);
    bytes
}

const STRICT: u32 = 1 << 11;
const OPTIMISE: u32 = 1 << 15;

/// (file, entry point, target)
const SHADERS: &[(&str, &str, &str)] = &[
    ("screen", "vs_main", "vs_5_0"),
    ("sdr", "ps_sdr", "ps_5_0"),
    ("simple", "ps_simple", "ps_5_0"),
    ("hdr", "ps_hdr", "ps_5_0"),
    ("blur", "ps_shrink", "ps_5_0"),
    ("blur", "ps_blur", "ps_5_0"),
    ("probe", "ps_probe", "ps_5_0"),
    ("differs", "ps_differs", "ps_5_0"),
];

fn compile_shaders() {
    let out = std::env::var("OUT_DIR").unwrap();
    let common = std::fs::read_to_string("src/shaders/common.hlsl").unwrap();
    for (file, entry, target) in SHADERS {
        let path = format!("src/shaders/{file}.hlsl");
        let source = format!(
            "{common}\n#line 1\n{}",
            std::fs::read_to_string(&path).unwrap()
        );
        let name = CString::new(path.clone()).unwrap();
        let entry_c = CString::new(*entry).unwrap();
        let target_c = CString::new(*target).unwrap();
        let (mut code, mut errors) = (std::ptr::null_mut(), std::ptr::null_mut());
        let result = unsafe {
            D3DCompile(
                source.as_ptr().cast(),
                source.len(),
                name.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                entry_c.as_ptr(),
                target_c.as_ptr(),
                STRICT | OPTIMISE,
                0,
                &mut code,
                &mut errors,
            )
        };
        let (code, errors) = unsafe { (take(code), take(errors)) };
        if result < 0 {
            panic!("{path} {entry}:\n{}", String::from_utf8_lossy(&errors));
        }
        std::fs::write(Path::new(&out).join(format!("{entry}.cso")), code).unwrap();
    }
}

/// `SCREENLUT_PACK` names a file with more filters. Everything works without it.
fn add_filters() {
    println!("cargo:rerun-if-env-changed=SCREENLUT_PACK");
    let data = match std::env::var("SCREENLUT_PACK") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            std::fs::read(path).expect("SCREENLUT_PACK can't be read")
        }
        _ => Vec::new(),
    };
    let (key, code) = new_key();
    let sealed = seal::seal(&key, &data).expect("SCREENLUT_PACK is damaged");
    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("filters.pack"), sealed).unwrap();
    std::fs::write(Path::new(&out).join("key.rs"), code).unwrap();
}

/// A new key for this build, and the code that puts it together. The key itself is never written
/// down: each of its bytes is worked out from random numbers, in its own way and in random order.
fn new_key() -> ([u8; 32], String) {
    const ROOM: usize = 1024;
    let mut room = [0u8; ROOM];
    OsRng.fill_bytes(&mut room);
    let any = |below: usize| OsRng.next_u32() as usize % below;
    let mut order: Vec<usize> = (0..32).collect();
    for i in (1..32).rev() {
        order.swap(i, any(i + 1));
    }
    let mut key = [0; 32];
    let mut steps = String::new();
    for at in order {
        let (a, b, c) = (any(ROOM), any(ROOM), any(ROOM));
        let (add, turn) = (any(256) as u8, 1 + any(7) as u32);
        key[at] = (room[a] ^ room[b]).wrapping_add(add).rotate_left(turn) ^ room[c];
        steps += &format!(
            "    key[{at}] = (room[{a}] ^ room[{b}]).wrapping_add({add}).rotate_left({turn}) ^ room[{c}];\n"
        );
    }
    let code = format!(
        "static ROOM: [u8; {ROOM}] = {room:?};\n\n\
         fn key() -> zeroize::Zeroizing<[u8; 32]> {{\n    \
         // Without this the compiler would write the finished key into the program\n    \
         let room = std::hint::black_box(&ROOM);\n    \
         let mut key = zeroize::Zeroizing::new([0; 32]);\n{steps}    key\n}}\n"
    );
    (key, code)
}

fn main() {
    use embed_manifest::manifest::{DpiAwareness, ExecutionLevel};
    use embed_manifest::{embed_manifest, new_manifest};

    compile_shaders();
    add_filters();
    embed_manifest(
        new_manifest("ScreenLUT.App")
            .requested_execution_level(ExecutionLevel::AsInvoker)
            .dpi_awareness(DpiAwareness::PerMonitorV2),
    )
    .expect("the manifest could not be added");

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/app.ico");
    resource.set("ProductName", "ScreenLUT");
    resource.set("FileDescription", "ScreenLUT");
    resource.set("LegalCopyright", "MIT licence");
    resource.compile().expect("the icon could not be added");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/shaders");
    println!("cargo:rerun-if-changed=src/presets/seal.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
}
