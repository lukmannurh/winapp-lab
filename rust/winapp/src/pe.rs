//! PE inspection: architecture, subsystem, .NET, imported DLLs.
//!
//! WinRun must run as many Windows apps as Wine can, and say plainly
//! why the rest cannot run. Reading the PE header before launch lets
//! the launcher route installers and batch files, skip the virtual
//! display for console apps, warn about missing runtime DLLs, and
//! reject a foreign-architecture binary with a clear message instead
//! of a cryptic Wine failure.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct PeInfo {
    pub arch: &'static str,
    pub subsystem: &'static str,
    pub dotnet: bool,
    pub dll: bool,
    pub imports: Vec<String>,
}

fn arch_name(machine: u16) -> &'static str {
    match machine {
        0x8664 => "x86_64",
        0x014c => "x86",
        0xaa64 => "arm64",
        0x01c0 | 0x01c4 => "arm",
        0x0200 => "ia64",
        _ => "unknown",
    }
}

/// True when this host can execute the architecture through Wine.
/// WoW64 covers x86 on an x86_64 host. Nothing here emulates a
/// foreign CPU: an ARM64 binary on x86_64 needs emulation WinRun
/// does not ship, and the same holds in reverse.
pub fn host_can_run(arch: &str) -> bool {
    match std::env::consts::ARCH {
        "x86_64" => matches!(arch, "x86_64" | "x86"),
        "aarch64" => arch == "arm64",
        other => arch == other,
    }
}

struct Reader(File);

impl Reader {
    fn bytes(&mut self, offset: u64, len: usize) -> Option<Vec<u8>> {
        self.0.seek(SeekFrom::Start(offset)).ok()?;
        let mut buf = vec![0u8; len];
        self.0.read_exact(&mut buf).ok()?;
        Some(buf)
    }
    fn u16_at(&mut self, offset: u64) -> Option<u16> {
        let b = self.bytes(offset, 2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32_at(&mut self, offset: u64) -> Option<u32> {
        let b = self.bytes(offset, 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn c_string(&mut self, offset: u64) -> Option<String> {
        let raw = self.bytes(offset, 256)?;
        let end = raw.iter().position(|b| *b == 0)?;
        Some(String::from_utf8_lossy(&raw[..end]).to_string())
    }
}

/// Inspect a PE file. None when the file is not a PE image (a Wine
/// builtin name, a batch file, a missing path).
pub fn inspect(path: &Path) -> Option<PeInfo> {
    let mut r = Reader(File::open(path).ok()?);
    if r.bytes(0, 2)? != b"MZ" {
        return None;
    }
    let pe = r.u32_at(0x3c)? as u64;
    if r.bytes(pe, 4)? != b"PE\0\0" {
        return None;
    }
    let coff = pe + 4;
    let machine = r.u16_at(coff)?;
    let sections = r.u16_at(coff + 2)? as u64;
    let opt_size = r.u16_at(coff + 16)? as u64;
    let characteristics = r.u16_at(coff + 18)?;
    let opt = coff + 20;
    let magic = r.u16_at(opt)?;
    let pe32_plus = match magic {
        0x20b => true,
        0x10b => false,
        _ => return None,
    };
    let subsystem = match r.u16_at(opt + 68)? {
        2 => "gui",
        3 => "console",
        _ => "other",
    };
    let dirs = opt + if pe32_plus { 112 } else { 96 };
    let dir = |r: &mut Reader, index: u64| -> Option<(u32, u32)> {
        let at = dirs + index * 8;
        Some((r.u32_at(at)?, r.u32_at(at + 4)?))
    };
    let dotnet = dir(&mut r, 14).map(|(rva, _)| rva != 0).unwrap_or(false);

    // Section table maps RVA to file offset for the import names.
    let table = opt + opt_size;
    let mut spans: Vec<(u32, u32, u32)> = Vec::new();
    for i in 0..sections.min(96) {
        let at = table + i * 40;
        let vsize = r.u32_at(at + 8).unwrap_or(0);
        let vaddr = r.u32_at(at + 12).unwrap_or(0);
        let raw = r.u32_at(at + 20).unwrap_or(0);
        spans.push((vaddr, vsize.max(1), raw));
    }
    let to_offset = |rva: u32| -> Option<u64> {
        for (vaddr, vsize, raw) in &spans {
            if rva >= *vaddr && rva < vaddr + vsize {
                return Some((raw + (rva - vaddr)) as u64);
            }
        }
        // Headers are mapped 1:1.
        if (rva as u64) < table + sections * 40 {
            Some(rva as u64)
        } else {
            None
        }
    };

    let mut imports = Vec::new();
    if let Some((rva, _)) = dir(&mut r, 1) {
        if rva != 0 {
            if let Some(mut at) = to_offset(rva) {
                for _ in 0..512 {
                    let name_rva = match r.u32_at(at + 12) {
                        Some(0) | None => break,
                        Some(v) => v,
                    };
                    if let Some(off) = to_offset(name_rva) {
                        if let Some(name) = r.c_string(off) {
                            if !name.is_empty() {
                                imports.push(name.to_lowercase());
                            }
                        }
                    }
                    at += 20;
                }
            }
        }
    }
    imports.sort();
    imports.dedup();
    Some(PeInfo {
        arch: arch_name(machine),
        subsystem,
        dotnet,
        dll: characteristics & 0x2000 != 0,
        imports,
    })
}

/// How a target file is handed to Wine.
#[derive(Debug, PartialEq)]
pub enum Route {
    /// wine <file> [args]
    Direct,
    /// wine msiexec /i <file> [args]
    Msi,
    /// wine cmd /c <file> [args]
    Batch,
    /// wine start <file> [args] (shortcuts, documents, associations)
    Start,
}

pub fn route(path: &Path) -> Route {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "msi" => Route::Msi,
        "bat" | "cmd" => Route::Batch,
        "lnk" | "url" => Route::Start,
        _ => Route::Direct,
    }
}

/// Runtime hint for a DLL Wine does not ship and apps often need.
fn hint(dll: &str) -> Option<&'static str> {
    let stem = dll.strip_suffix(".dll").unwrap_or(dll);
    if stem.starts_with("msvcp") || stem.starts_with("vcruntime") || stem.starts_with("msvcr") {
        Some("Microsoft Visual C++ runtime")
    } else if stem.starts_with("d3dx") || stem.starts_with("xaudio") || stem.starts_with("xinput") {
        Some("DirectX runtime")
    } else if stem == "ucrtbase" || stem.starts_with("api-ms-win-crt") {
        Some("Universal C runtime")
    } else if stem.starts_with("mscoree") || stem.starts_with("mscorlib") {
        Some(".NET runtime")
    } else {
        None
    }
}

/// Imported DLLs found in none of the search directories. The app
/// directory counts first, then the prefix system directories, then
/// the Wine library directories for both architectures.
pub fn missing_imports(info: &PeInfo, app_dir: &Path, search: &[PathBuf]) -> Vec<String> {
    // One directory scan per search path, not one per import:
    // system32 holds thousands of files.
    let mut found = std::collections::HashSet::new();
    for dir in std::iter::once(&app_dir.to_path_buf()).chain(search.iter()) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                found.insert(entry.file_name().to_string_lossy().to_lowercase());
            }
        }
    }
    let present = |dll: &str| -> bool { found.contains(dll) };
    info.imports
        .iter()
        .filter(|dll| !dll.starts_with("api-ms-") && !dll.starts_with("ext-ms-"))
        .filter(|dll| !present(dll))
        .map(|dll| match hint(dll) {
            Some(h) => format!("{} ({})", dll, h),
            None => dll.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smallest PE image the parser accepts, with one import.
    fn synthetic(machine: u16, subsystem: u16, import: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[0] = b'M';
        b[1] = b'Z';
        b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        b[coff..coff + 2].copy_from_slice(&machine.to_le_bytes());
        b[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
        let plus = machine == 0x8664 || machine == 0xaa64;
        let opt_size: u16 = if plus { 240 } else { 224 };
        b[coff + 16..coff + 18].copy_from_slice(&opt_size.to_le_bytes());
        let opt = coff + 20;
        b[opt..opt + 2].copy_from_slice(&(if plus { 0x20bu16 } else { 0x10b }).to_le_bytes());
        b[opt + 68..opt + 70].copy_from_slice(&subsystem.to_le_bytes());
        let dirs = opt + if plus { 112 } else { 96 };
        // Import directory at RVA 0x1000, .NET directory empty.
        b[dirs + 8..dirs + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        b[dirs + 12..dirs + 16].copy_from_slice(&40u32.to_le_bytes());
        let table = opt + opt_size as usize;
        b[table + 8..table + 12].copy_from_slice(&0x200u32.to_le_bytes());
        b[table + 12..table + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        b[table + 20..table + 24].copy_from_slice(&0x200u32.to_le_bytes());
        // Import descriptor at file 0x200, name at 0x230 (RVA 0x1030).
        b[0x20c..0x210].copy_from_slice(&0x1030u32.to_le_bytes());
        b[0x230..0x230 + import.len()].copy_from_slice(import.as_bytes());
        b
    }

    fn inspect_bytes(bytes: &[u8]) -> Option<PeInfo> {
        let path =
            std::env::temp_dir().join(format!("winrun-pe-{}-{:p}.exe", std::process::id(), bytes));
        std::fs::write(&path, bytes).unwrap();
        let info = inspect(&path);
        let _ = std::fs::remove_file(&path);
        info
    }

    #[test]
    fn reads_arch_subsystem_and_imports() {
        let info = inspect_bytes(&synthetic(0x8664, 2, "KERNEL32.dll")).unwrap();
        assert_eq!(info.arch, "x86_64");
        assert_eq!(info.subsystem, "gui");
        assert_eq!(info.imports, vec!["kernel32.dll"]);
        assert!(!info.dotnet);
    }

    #[test]
    fn reads_32bit_console_and_arm64() {
        let info = inspect_bytes(&synthetic(0x014c, 3, "msvcrt.dll")).unwrap();
        assert_eq!(info.arch, "x86");
        assert_eq!(info.subsystem, "console");
        let info = inspect_bytes(&synthetic(0xaa64, 2, "KERNEL32.dll")).unwrap();
        assert_eq!(info.arch, "arm64");
    }

    #[test]
    fn rejects_non_pe() {
        assert!(inspect_bytes(b"hello world, not a PE file at all......").is_none());
        assert!(inspect(Path::new("/nonexistent/App.exe")).is_none());
    }

    #[test]
    fn routes_by_extension() {
        assert_eq!(route(Path::new("setup.msi")), Route::Msi);
        assert_eq!(route(Path::new("go.BAT")), Route::Batch);
        assert_eq!(route(Path::new("go.cmd")), Route::Batch);
        assert_eq!(route(Path::new("App.lnk")), Route::Start);
        assert_eq!(route(Path::new("App.exe")), Route::Direct);
        assert_eq!(route(Path::new("hostname.exe")), Route::Direct);
    }

    #[test]
    fn host_arch_gate() {
        if std::env::consts::ARCH == "x86_64" {
            assert!(host_can_run("x86_64"));
            assert!(host_can_run("x86"));
            assert!(!host_can_run("arm64"));
        }
    }

    #[test]
    fn missing_imports_warn_with_hints() {
        let info = PeInfo {
            arch: "x86_64",
            subsystem: "gui",
            dotnet: false,
            dll: false,
            imports: vec![
                "kernel32.dll".into(),
                "vcruntime140.dll".into(),
                "api-ms-win-crt-runtime-l1-1-0.dll".into(),
            ],
        };
        let dir = std::env::temp_dir().join(format!("winrun-pe-miss-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("KERNEL32.DLL"), b"x").unwrap();
        let missing = missing_imports(&info, &dir, &[]);
        assert_eq!(
            missing,
            vec!["vcruntime140.dll (Microsoft Visual C++ runtime)"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
