use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let xdg_xml = "/usr/share/wayland-protocols/stable/xdg-shell/xdg-shell.xml";
    let wlr_xml = "protocols/wlr-layer-shell-unstable-v1.xml";

    println!("cargo:rerun-if-changed=c_src/wl_bg.c");
    println!("cargo:rerun-if-changed={wlr_xml}");

    let xdg_h = out_dir.join("xdg-shell-client-protocol.h");
    let xdg_c = out_dir.join("xdg-shell-protocol.c");
    let wlr_h = out_dir.join("wlr-layer-shell-unstable-v1-client-protocol.h");
    let wlr_c = out_dir.join("wlr-layer-shell-unstable-v1-protocol.c");

    assert!(Command::new("wayland-scanner")
        .args(["client-header", xdg_xml, xdg_h.to_str().unwrap()])
        .status().unwrap().success());
    assert!(Command::new("wayland-scanner")
        .args(["private-code", xdg_xml, xdg_c.to_str().unwrap()])
        .status().unwrap().success());
    assert!(Command::new("wayland-scanner")
        .args(["client-header", wlr_xml, wlr_h.to_str().unwrap()])
        .status().unwrap().success());
    assert!(Command::new("wayland-scanner")
        .args(["private-code", wlr_xml, wlr_c.to_str().unwrap()])
        .status().unwrap().success());

    let objs = [
        ("xdg_proto.o", xdg_c.to_str().unwrap()),
        ("wlr_proto.o", wlr_c.to_str().unwrap()),
        ("wl_bg.o", "c_src/wl_bg.c"),
    ];
    let mut obj_paths = Vec::new();
    for (oname, src) in objs {
        let op = out_dir.join(oname);
        assert!(Command::new("gcc")
            .args(["-O3", "-fPIC", "-I", out_dir.to_str().unwrap(), "-c", src, "-o", op.to_str().unwrap()])
            .status().unwrap().success());
        obj_paths.push(op);
    }

    let lib_a = out_dir.join("liblamnawl.a");
    let mut ar = Command::new("ar");
    ar.arg("rcs").arg(&lib_a);
    for op in &obj_paths {
        ar.arg(op);
    }
    assert!(ar.status().unwrap().success());

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=lamnawl");
    println!("cargo:rustc-link-lib=dylib=wayland-client");
}
