use std::ffi::CString;
use std::process;

fn mount_fs(source: &str, target: &str, fstype: &str, flags: libc::c_ulong) {
    let src = CString::new(source).unwrap();
    let tgt = CString::new(target).unwrap();
    let fst = CString::new(fstype).unwrap();
    unsafe {
        libc::mkdir(tgt.as_ptr(), 0o755);
        libc::mount(
            src.as_ptr(),
            tgt.as_ptr(),
            fst.as_ptr(),
            flags,
            std::ptr::null(),
        );
    }
}

fn main() {
    // 1. Minimal virtual filesystems required by Linux userspace
    mount_fs("proc", "/proc", "proc", 0);
    mount_fs("sysfs", "/sys", "sysfs", 0);
    mount_fs("devtmpfs", "/dev", "devtmpfs", 0);

    // 2. Replace PID 1 image directly with `raptord` (zero extra parent process)
    let path = CString::new("/raptord").unwrap();
    let argv = [path.as_ptr(), std::ptr::null()];
    unsafe {
        libc::execv(path.as_ptr(), argv.as_ptr());
    }

    // Only reached if execv fails
    eprintln!("raptor-init: failed to exec /raptord");
    process::exit(1);
}