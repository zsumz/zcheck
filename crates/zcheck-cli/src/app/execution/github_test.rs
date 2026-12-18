//! Focused encoding and bounded-context tests for GitHub reporting.

use std::fs;

use super::{
    MAX_ANNOTATION_BYTES, MAX_ANNOTATION_TITLE_BYTES, bounded, command, escape_data,
    escape_property, read_tail, safe_lines,
};

sprock::spec! {
    "workflow command fields follow toolkit escaping";
    expect:
        escape_data("100%\r\nnext") == "100%25%0D%0Anext";
        escape_property("task:a,b%") == "task%3Aa%2Cb%25";
}

sprock::spec! {
    "annotations are utf8 safe and strictly bounded";
    given:
        let source = "🦀".repeat(MAX_ANNOTATION_BYTES);
    when:
        let result = bounded(&source, MAX_ANNOTATION_BYTES);
    then:
        result.len() <= MAX_ANNOTATION_BYTES;
        result.ends_with("[truncated by zcheck]");
        let encoded = command(
            "error",
            Some(&"title".repeat(1024)),
            &"%\r\n🦀".repeat(4096),
        );
        !encoded.contains('\r') && !encoded.contains('\n');
        encoded.len() <= MAX_ANNOTATION_BYTES + MAX_ANNOTATION_TITLE_BYTES + 32;
}

sprock::spec! {
    "grouped task data cannot start a workflow command";
    given:
        let mut lines = Vec::new();
        safe_lines("path", "one\n::error::injected\rnext\0", &mut lines);
    expect:
        lines == ["| path: one", "| ::error::injected�next�"];
        lines.iter().all(|line| line.starts_with("| "));
}

sprock::spec! {
    "failure context reads only a bounded complete line tail";
    given:
        let directory =
            std::env::temp_dir().join(format!("zcheck-github-tail-{}", std::process::id()));
        assert!(fs::create_dir_all(&directory).is_ok());
        let path = directory.join("task.log");
        let source = format!("partial{}\nlast-one\nlast-two\n", "x".repeat(20 * 1024));
        assert!(fs::write(&path, source).is_ok());
    when:
        let tail = read_tail(&path);
    then:
        tail.as_deref()
            .is_ok_and(|value| value == "last-one\nlast-two");
        fs::remove_dir_all(directory).is_ok();
}
