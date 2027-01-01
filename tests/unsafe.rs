use bija::{Profile, compile_source, compile_with_profile};
use std::process::Command;

const UART: &str = include_str!("../examples/virt/uart.bija");

fn reject(src: &str, code: &str) {
    let error = compile_with_profile(src, Profile::System).err().expect(src);
    assert_eq!(error.code, code, "{src}: {error}");
}

#[test]
fn application_rejects_unused_unsafe_and_templates() {
    for src in [
        UART,
        "fn f{T}(v T):\n\tunsafe(mmio, \"unused\"):\n\t\tmmio_read_u32(0)\n\t.\n.",
        "unsafe fn f():\n\tprint(1)\n.",
        "mmio_read_u32(0)",
    ] {
        assert_eq!(compile_source(src).err().unwrap().code, "E_SYSTEM");
    }
}

#[test]
fn unsafe_is_lexical_and_keeps_ordinary_checks() {
    for src in [
        "mmio_read_u32(0)",
        "unsafe(call, \"wrong\"):\n\tmmio_read_u32(0)\n.",
        "unsafe(pointer, \"unsupported\"):\n\tprint(1)\n.",
        "unsafe(mmio, \"   \"):\n\tmmio_read_u32(0)\n.",
        "unsafe(mmio, \"outer\"):\n\tunsafe(call, \"inner\"):\n\t\tmmio_read_u32(0)\n\t.\n.",
        "unsafe fn f():\n\tmmio_read_u32(0)\n.",
        "unsafe fn main():\n\tprint(1)\n.",
        "unsafe fn f():\n\tprint(1)\n.\nfn main():\n\tf()\n.",
        "unsafe fn f():\n\tprint(1)\n.\nfn main():\n\tunsafe(call, \"once\"):\n\t\tf()\n\t.\n\tf()\n.",
    ] {
        reject(src, "E_UNSAFE");
    }
    reject(
        "struct A:\n\tx Int\n.\nfn main():\n\tlet a = A(x = 1)\n\tunsafe(call, \"test\"):\n\t\tlet b = a#\n\t\tprint(a.x)\n\t.\n.",
        "E_MOVED",
    );
    reject(
        "unsafe(mmio, \"test\"):\n\tmmio_write_u32(true, 0)\n.",
        "E_TYPE",
    );
}

#[test]
fn uart_host_simulation_and_audit() {
    let program = compile_with_profile(UART, Profile::System).unwrap();
    let mut out = vec![];
    program.run("main", &[], &mut out).unwrap();
    assert_eq!(out, b"Atrue\n");
    assert!(
        program
            .run("uart_send", &[bija::Value::Byte(65)], vec![])
            .is_err()
    );
    let report = Command::new(env!("CARGO_BIN_EXE_bija"))
        .args(["audit", "examples/virt/uart.bija"])
        .output()
        .unwrap();
    assert!(report.status.success());
    let text = String::from_utf8(report.stdout).unwrap();
    assert!(
        text.contains("uart_send [MMIO]") && text.contains("main [CALL]"),
        "{text}"
    );
    for bad in ["mmio_read_u32(0)", "mmio_write_u32(150994968, 1)"] {
        let program = compile_with_profile(
            &format!("unsafe(mmio, \"bad address\"):\n\t{bad}\n."),
            Profile::System,
        )
        .unwrap();
        assert_eq!(program.run("main", &[], vec![]).unwrap_err().code, "R_MMIO");
    }
}

#[test]
fn import_preserves_unsafe_contract() {
    let dir = std::env::temp_dir().join(format!("bija-contract-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("driver.bija"),
        "pub unsafe fn poke():\n\tprint(1)\n.",
    )
    .unwrap();
    let file = dir.join("main.bija");
    std::fs::write(&file, "import driver\ndriver.poke()").unwrap();
    for (profile, code) in [
        (Profile::System, "E_UNSAFE"),
        (Profile::Application, "E_SYSTEM"),
    ] {
        assert_eq!(
            bija::Sources::default()
                .compile(&file, profile)
                .err()
                .unwrap()
                .code,
            code
        );
    }
    std::fs::write(
        &file,
        "import driver\nunsafe(call, \"configured\"):\n\tdriver.poke()\n.",
    )
    .unwrap();
    bija::Sources::default()
        .compile(&file, Profile::System)
        .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
