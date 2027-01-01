use bija::{Profile, compile_with_profile};
use std::{fs, process::Command};

#[test]
fn board_build_checks_profile_and_feature_support() {
    let path = std::env::temp_dir().join(format!("bija-rejected-{}.bin", std::process::id()));
    for (profile, src) in [
        (Profile::Application, "print(1)"),
        (Profile::System, "let a = [1,2]\nprint(a[0])"),
    ] {
        let program = compile_with_profile(src, profile).unwrap();
        assert!(program.build_virt(&path).is_err());
        assert!(!path.exists());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_bija"))
        .args([
            "build",
            "--target",
            "aarch64-virt",
            "examples/sales/main.bija",
            "-o",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_SYSTEM"));
    assert!(!path.exists());
}

#[test]
#[ignore = "Clang、rust-lld と BIJA_ARM64_RUNNER が必要"]
fn boot_and_compare_uart() {
    let runner = std::env::var_os("BIJA_ARM64_RUNNER").unwrap();
    let dir = std::env::temp_dir().join(format!("bija-virt-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let image = dir.join("image.bin");
    for (i,src) in [
        include_str!("../examples/virt/main.bija"),
        include_str!("../examples/virt/uart.bija"),
        "unsafe(mmio, \"invalid register\"):\n\tmmio_write_u32(0, 65)\n.",
        "fn main(n Byte = 255):\n\tprint(n + 1)\n.",
        "fn main(n U64 = 18446744073709551615):\n\tprint(n)\n\tprint(n as Int)\n.",
        include_str!("../examples/defer.bija"),
        "fn edit(n Int!) Int!:\n\treturn n!\n.\nfn main():\n\tvar n = 1\n\tlet v = edit(n!)\n\tv += 5\n\tprint(n)\n.",
        include_str!("../examples/fibonacci.bija"),
        include_str!("../examples/iterative.bija"),
        include_str!("../examples/when.bija"),
        "fn main(n Int = 3):\n\tprint(n ** 5)\n\tprint(n << 2)\n\tprint(n % 2)\n\tprint(n > 0 and n < 4)\n\tprint(\"種\")\n.",
        "fn inc(n Int!):\n\tn += 1\n.\nfn main():\n\tvar n = 10\n\tinc(n!)\n\tprint(n)\n.",
        "fn main(n Int = 0):\n\tprint(4 / n)\n.",
        "fn main(n Int = 1):\n\tprint(9223372036854775807 + n)\n.",
        "fn main(n Int = 0):\n\tfor i in range(1,2,n):\n\t\tprint(i)\n\t.\n.",
        "fn main(n Int = 64):\n\tprint(1 << n)\n.",
    ].into_iter().enumerate(){
        let program=compile_with_profile(src,Profile::System).unwrap();
        let mut expected=vec![];
        if let Err(e)=program.run("main",&[],&mut expected) {
            expected.extend_from_slice(format!("{}\n",e.code).as_bytes());
        }
        program.build_virt(&image).unwrap();
        assert!(program.build_virt(&image).is_err());
        let output=Command::new(&runner).arg(&image).output().unwrap();
        assert!(output.status.success(),"case {i}: {:?}",output);
        assert_eq!(output.stdout,expected,"case {i}");
        fs::remove_file(&image).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
