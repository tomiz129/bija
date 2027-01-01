//! Local HTML edition. rustdoc is part of the existing Rust toolchain.
use std::{fmt::Write, fs, path::Path, process::Command};

fn colour(html: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = html;
    while let Some((before, after)) = rest.split_once("<pre class=\"language-bija") {
        out.push_str(before);
        let (_, code) = after
            .split_once("<code>")
            .ok_or("コードの開始位置がありません")?;
        let (encoded, tail) = code
            .split_once("</code></pre>")
            .ok_or("コードの終端がありません")?;
        let raw = encoded
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&");
        out.push_str("<pre class=\"language-bija\"><code>");
        bija::highlight(&raw, |kind, part| {
            let escaped = part
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            if kind.is_empty() {
                out.push_str(&escaped);
            } else {
                write!(out, "<span class=\"{kind}\">{escaped}</span>").unwrap();
            }
        });
        out.push_str("</code></pre>");
        rest = tail;
    }
    out.push_str(rest);
    Ok(out)
}

pub fn build() -> super::Outcome {
    build_edition("", "en", "A Tour of Bija")?;
    build_edition(".ja", "ja", "Bija ツアー")
}

fn build_edition(suffix: &str, lang: &str, label: &str) -> super::Outcome {
    let dest = Path::new("target/tutorial");
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    fs::copy("docs/brand/logo.png", dest.join("logo.png")).map_err(|e| e.to_string())?;
    let mut nav = format!(
        "<nav><a href=\"README{suffix}.html\"><img src=\"logo.png\" alt=\"Bija\" width=\"150\" height=\"50\">{label}</a>",
    );
    let mut pages = vec!["README".to_owned()];
    for n in 1..=super::LESSONS {
        pages.push(format!("{n:02}"));
    }
    pages.push("reference".to_owned());
    for name in &pages {
        let path = format!("docs/tutorial/{name}{suffix}.md");
        let status = Command::new("rustdoc")
            .arg("--crate-name=bija_guide")
            .args(["--edition", "2024", "--markdown-no-toc", &path, "-o"])
            .arg(dest)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(path);
        }
        if name != "README" {
            let md = fs::read_to_string(path).map_err(|e| e.to_string())?;
            let title = md.lines().next().unwrap_or("").trim_start_matches("# ");
            write!(nav, "<a href=\"{name}{suffix}.html\">{title}</a>").unwrap();
        }
    }
    nav.push_str("</nav>");
    for name in &pages {
        let file = dest.join(format!("{name}{suffix}.html"));
        let mut html = fs::read_to_string(&file)
            .map_err(|e| e.to_string())?
            .replace("lang=\"en\"", &format!("lang=\"{lang}\""))
            .replace("href=\"../", "href=\"../../docs/tutorial/../");
        // The navigation already carries the logo on every HTML page.
        html = html.replace(
            r#"<img src="../brand/logo.png" alt="Bija" width="240">"#,
            "",
        );
        for page in &pages {
            html = html.replace(
                &format!("href=\"{page}.ja.md\""),
                &format!("href=\"{page}.ja.html\""),
            );
            html = html.replace(
                &format!("href=\"{page}.md\""),
                &format!("href=\"{page}.html\""),
            );
        }
        let menu = nav.replace(
            &format!("href=\"{name}{suffix}.html\""),
            &format!("aria-current=\"page\" href=\"{name}{suffix}.html\""),
        );
        html = html
            .replace(
                "</head>",
                concat!("<style>", include_str!("tutorial.css"), "</style></head>"),
            )
            .replace("<body class=\"rustdoc\">", &format!("<body>{menu}<main>"))
            .replace("</body>", "</main></body>");
        // Long tours should open with the current topic visible in the menu.
        html = html.replace(
            "</body>",
            r#"<script>
const active = document.querySelector('nav [aria-current]');
if (active) {
    const menu = active.parentElement;
    if (menu.scrollWidth > menu.clientWidth) {
        menu.scrollLeft = active.offsetLeft - (menu.clientWidth - active.offsetWidth) / 2;
    } else if (menu.scrollHeight > menu.clientHeight) {
        menu.scrollTop = active.offsetTop - menu.clientHeight / 2;
    }
}
</script></body>"#,
        );
        fs::write(file, colour(&html)?).map_err(|e| e.to_string())?;
    }
    println!("target/tutorial/README{suffix}.html");
    Ok(())
}

#[test]
fn html_escapes_source_after_highlighting() {
    let html = colour(
        "<pre class=\"language-bija\"><code>print(&quot;&lt;tag&gt;&amp;&quot;)</code></pre>",
    )
    .unwrap();
    assert!(html.contains("class=\"function\">print</span>"));
    assert!(html.contains("&lt;tag&gt;&amp;"));
    assert!(!html.contains("<tag>"));
}
