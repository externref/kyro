use crate::project::Project;
use std::{
    ffi::c_void,
    io::{Error, ErrorKind, Result},
    os::windows::ffi::OsStrExt,
    path::Path,
    time::Duration,
};

const RT_VERSION: *const u16 = 16 as *const u16;
const ENGLISH: u16 = 0x0409;
const UNICODE: u16 = 0x04B0;
const ATTEMPTS: usize = 5;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn BeginUpdateResourceW(file: *const u16, delete_existing: i32) -> *mut c_void;
    fn UpdateResourceW(
        update: *mut c_void,
        kind: *const u16,
        name: *const u16,
        language: u16,
        data: *const c_void,
        size: u32,
    ) -> i32;
    fn EndUpdateResourceW(update: *mut c_void, discard: i32) -> i32;
}

struct Block {
    bytes: Vec<u8>,
}

impl Block {
    fn new(key: &str, value: &[u8], is_text: bool) -> Self {
        let length = if is_text {
            value.len() / 2
        } else {
            value.len()
        };
        let mut bytes = vec![0, 0];
        bytes.extend((length as u16).to_le_bytes());
        bytes.extend(u16::from(is_text).to_le_bytes());
        bytes.extend(wide(key));
        let mut block = Self { bytes };
        block.append(value);
        block
    }

    fn append(&mut self, bytes: &[u8]) {
        if !bytes.is_empty() {
            self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
            self.bytes.extend(bytes);
        }
    }

    fn with(mut self, children: impl IntoIterator<Item = Block>) -> Result<Self> {
        for child in children {
            self.append(&child.finish()?);
        }
        Ok(self)
    }

    fn finish(mut self) -> Result<Vec<u8>> {
        let length = u16::try_from(self.bytes.len())
            .map_err(|_| Error::new(ErrorKind::InvalidInput, "the description is too long"))?;
        self.bytes[..2].copy_from_slice(&length.to_le_bytes());
        Ok(self.bytes)
    }
}

fn wide(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

fn numbers(version: &str) -> [u16; 4] {
    let mut numbers = [0; 4];
    let version = version.trim_start_matches('v');
    let end = version.find(['-', '+']).unwrap_or(version.len());
    for (number, part) in numbers.iter_mut().zip(version[..end].split('.')) {
        *number = part.parse().unwrap_or(0);
    }
    numbers
}

fn describe(project: &Project, file_name: &str) -> Result<Vec<u8>> {
    let version = project.version.as_deref().unwrap_or("0.0.0");
    let [major, minor, patch, build] = numbers(version).map(u32::from);
    let (high, low) = (major << 16 | minor, patch << 16 | build);
    let fixed: Vec<u8> = [
        0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();

    let description = project.description.as_ref().unwrap_or(&project.name);
    let texts = [
        ("FileDescription", description.as_str()),
        ("FileVersion", version),
        ("InternalName", &project.name),
        ("OriginalFilename", file_name),
        ("ProductName", &project.name),
        ("ProductVersion", version),
    ];
    let texts = texts.map(|(key, text)| Block::new(key, &wide(text), true));
    let table = Block::new(&format!("{ENGLISH:04X}{UNICODE:04X}"), &[], true).with(texts)?;
    let translation = [ENGLISH.to_le_bytes(), UNICODE.to_le_bytes()].concat();
    let translation = Block::new("Translation", &translation, false);
    Block::new("VS_VERSION_INFO", &fixed, false)
        .with([
            Block::new("StringFileInfo", &[], true).with([table])?,
            Block::new("VarFileInfo", &[], true).with([translation])?,
        ])?
        .finish()
}

fn update(path: &[u16], data: &[u8]) -> Result<()> {
    unsafe {
        let update = BeginUpdateResourceW(path.as_ptr(), 0);
        if update.is_null() {
            return Err(Error::last_os_error());
        }
        let added = UpdateResourceW(
            update,
            RT_VERSION,
            std::ptr::without_provenance(1),
            ENGLISH,
            data.as_ptr().cast(),
            data.len() as u32,
        );
        if added == 0 {
            let error = Error::last_os_error();
            EndUpdateResourceW(update, 1);
            return Err(error);
        }
        if EndUpdateResourceW(update, 0) == 0 {
            return Err(Error::last_os_error());
        }
    }
    Ok(())
}

pub fn write(project: &Project, executable: &Path, file_name: &str) -> Result<()> {
    let data = describe(project, file_name)?;
    let path: Vec<u16> = executable.as_os_str().encode_wide().chain([0]).collect();
    let mut result = update(&path, &data);
    for _ in 1..ATTEMPTS {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        result = update(&path, &data);
    }
    result
}
