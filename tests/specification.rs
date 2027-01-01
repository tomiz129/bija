use bija::{Profile, Sources, compile_source};
use std::{fs, path::Path};

#[test]
fn every_guide_example_matches_its_output() {
    let guide = include_str!("../docs/specification.md");
    assert_eq!(
        examples(guide),
        examples(include_str!("../docs/言語仕様.md"))
    );
    let mut output = Vec::new();
    let mut waiting = false;
    let mut count = 0;
    for fence in guide.split("```").skip(1).step_by(2) {
        let (language, src) = fence.split_once('\n').unwrap();
        if let Some(name) = language.strip_prefix("bija-file ") {
            let file = Path::new("examples/modules").join(name);
            assert_eq!(fs::read_to_string(&file).unwrap(), src);
            if name == "main.bija" {
                Sources::default()
                    .compile(&file, Profile::Application)
                    .unwrap()
                    .run("main", &[], &mut output)
                    .unwrap();
                waiting = true;
            }
        } else if language == "bija" {
            assert!(!waiting);
            let program = compile_source(src).unwrap_or_else(|e| panic!("{e}\n{src}"));
            program.run("main", &[], &mut output).unwrap();
            waiting = true;
        } else if language == "output" {
            assert!(waiting);
            assert_eq!(String::from_utf8(std::mem::take(&mut output)).unwrap(), src);
            waiting = false;
            count += 1;
        } else {
            panic!("unknown example {language}")
        }
    }
    assert!(!waiting);
    assert!(count >= 10);
}

fn examples(text: &str) -> Vec<&str> {
    text.split("```").skip(1).step_by(2).collect()
}

#[test]
fn tutorial_editions_share_examples_and_exercises() {
    for n in 1..=21 {
        let en = fs::read_to_string(format!("docs/tutorial/{n:02}.md")).unwrap();
        let ja = fs::read_to_string(format!("docs/tutorial/{n:02}.ja.md")).unwrap();
        let (lesson, exercise) = en.split_once("\n## Exercise\n").unwrap();
        let (original, task) = ja.split_once("\n## 腕試し\n").unwrap();
        assert_eq!(examples(lesson), examples(original), "lesson {n}");
        assert_eq!(examples(exercise), examples(task), "exercise {n}");
    }
}
