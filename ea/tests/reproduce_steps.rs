//! `ea steps`: the Markdown block that tells a reader how to reproduce a case, with `ea` or by
//! hand. It is written from the case, its records, the repository's `ea.json` and its remote, and
//! it refuses a record a reader could not fetch or should not see listed.

mod common;
use common::*;
use serde_json::json;

const C: &str = "2026-03-01-fan-hum";
const REMOTE: &str = "https://example.org/owner/fan-cards.git";

/// The block for fan-hum, with the data root of a new copy at `data` inside it and no run log.
const BLOCK: &str = r#"## How to reproduce: Fan 2: does the hum rise before a bearing change?

You need:
- git and curl;
- R 4.5.0, with the packages data.table and ggplot2 from CRAN;
- somepkg, which is not on CRAN: github.com/owner/repo, folder somepkg;
- unzip, on the command line.

The data comes from its origin. It is not part of this repository.

- **Fan hum, one value a day** (`fan-hum`), from https://example.org/fan-hum, licence CC-BY-4.0.
  - `fan-hum.csv`: 29 bytes, SHA-256 `31c7f8eb62619e9df155f9d99959adbb788a8d23eccfaca1bd97ff876075ec83`
  - Cite as: Someone (2026). Fan hum. Example Archive.

With the tool (needs cargo):

```sh
git clone https://example.org/owner/fan-cards.git
cd fan-cards
bin/ea reproduce 2026-03-01-fan-hum
```

By hand:

```sh
mkdir -p data/files/example/fan-hum
curl -L -o data/files/example/fan-hum/fan-hum.csv https://example.org/files/fan-hum.csv
shasum -a 256 data/files/example/fan-hum/fan-hum.csv   # 31c7f8eb62619e9df155f9d99959adbb788a8d23eccfaca1bd97ff876075ec83
Rscript cases/2026-03-01-fan-hum/run.R
git status --short cases/2026-03-01-fan-hum   # lists nothing when the rebuild is identical
```

On another machine or version the last digits may differ; the verdicts should not. `bin/ea compare` says which it is. Figures are rebuilt and not compared.
"#;

/// A committed bench with a web remote.
fn with_remote() -> Bench {
    let bench = bench("reproduce");
    bench.commit_all();
    bench.git(&["remote", "add", "origin", REMOTE]);
    bench
}

/// `ea steps CASE`, with the data root of a new copy at `data` inside the copy unless `env` says
/// otherwise. No absolute path may be printed.
fn steps(bench: &Bench, case: &str, env: &[(&str, &str)]) -> (i32, String, String) {
    let data = bench.data();
    let mut all: Vec<(&str, &str)> = vec![("EA_TEST_DATA_ROOT", &data)];
    all.extend_from_slice(env);
    let (code, out, err) = bench.ea(&["steps", case], &all);
    no_path_in(&(out.clone() + &err), &[&bench.books.root, &bench.tools.root]);
    (code, out, err)
}

#[test]
fn the_block_for_a_case() {
    let bench = with_remote();
    let (code, out, err) = steps(&bench, C, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, BLOCK);
}

#[test]
fn steps_asks_for_the_data_root_of_a_new_copy() {
    let bench = with_remote();
    let tools = bench.tools.root.display().to_string();
    let (code, out, err) = steps(&bench, C, &[("EA_DATA_ROOT", &tools)]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out, BLOCK);
}

#[test]
fn a_data_root_outside_the_repository_is_exported() {
    let bench = with_remote();
    let outside = bench.tools.root.join("data").display().to_string();
    let (code, out, err) = steps(&bench, C, &[("EA_TEST_DATA_ROOT", &outside)]);
    assert_eq!(code, 0, "{out}{err}");
    let by_hand = &out[out.find("By hand:").unwrap()..];
    let lines: Vec<&str> = by_hand.lines().collect();
    assert_eq!(lines[2..5], ["```sh", "export EA_DATA_ROOT=\"$PWD/data\"", "mkdir -p \"$EA_DATA_ROOT/files/example/fan-hum\""]);
    assert!(out.contains("shasum -a 256 \"$EA_DATA_ROOT/files/example/fan-hum/fan-hum.csv\"   # 31c7"), "{out}");
}

#[test]
fn a_case_with_python_needs_uv() {
    let bench = bench("reproduce");
    put(&bench.books.root, &format!("cases/{C}/py/means.py"), "# made up\n");
    bench.commit_all();
    bench.git(&["remote", "add", "origin", REMOTE]);
    let (code, out, err) = steps(&bench, C, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("- uv, for the case's Python in cases/2026-03-01-fan-hum/py/;\n- unzip, on the command line.\n"), "{out}");
}

#[test]
fn the_closing_lines_follow_the_run_log() {
    let bench = with_remote();
    put(
        &bench.scratch_dir(),
        "runs.log",
        &format!("{C}\t2026-03-05T10:00:00Z\t125\tfresh\t0\n{C}\t2026-03-06T10:00:00Z\t130\tfresh\t0\treproduced exactly\n"),
    );
    let (code, out, err) = steps(&bench, C, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.ends_with(
            "On the author's machine a rerun from a fresh download is identical.\n\
             On another machine or version the last digits may differ; the verdicts should not. \
             `bin/ea compare` says which it is. Figures are rebuilt and not compared.\n\
             The last full rebuild from an empty cache took 3 min on the author's machine.\n"
        ),
        "{out}"
    );
}

#[test]
fn steps_refuses_a_file_with_no_address() {
    let bench = with_remote();
    edit(&bench.books.root, "datasets/fan-hum.json", |record| {
        record.as_object_mut().unwrap().remove("download_url");
    });
    let (code, out, err) = steps(&bench, C, &[]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(err, "ea: steps: fan-hum: rel_path has no address\n");
}

#[test]
fn steps_refuses_a_record_not_published() {
    let bench = with_remote();
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["publish"]["decision"] = json!("no"));
    let (code, _, err) = steps(&bench, C, &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: fan-hum: publish is no, not yes\n");
}

#[test]
fn steps_refuses_a_record_not_open() {
    let bench = with_remote();
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["access"] = json!("sign-in"));
    let (code, _, err) = steps(&bench, C, &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: fan-hum: access is sign-in, not open\n");
}

#[test]
fn steps_refuses_a_listing_that_holds_the_outcome() {
    let bench = with_remote();
    let (code, _, err) = steps(&bench, "2026-03-02-belt-wear", &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: belt-b: its listing holds the outcome\n");
}

#[test]
fn steps_refuses_a_remote_that_is_not_a_web_address() {
    let bench = bench("reproduce");
    bench.commit_all();
    let folder = bench.tools.root.display().to_string();
    bench.git(&["remote", "add", "origin", &folder]);
    let (code, _, err) = steps(&bench, C, &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: the remote origin is not a web address, so the clone line cannot be written\n");
}

#[test]
fn steps_refuses_a_case_with_no_remote() {
    let bench = bench("reproduce");
    bench.commit_all();
    let (code, _, err) = steps(&bench, C, &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: there is no remote origin, so the clone line cannot be written\n");
}

#[test]
fn steps_refuses_when_the_data_root_of_a_new_copy_is_not_known() {
    let bench = with_remote();
    let (code, _, err) = bench.ea(&["steps", C], &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: the data root of a new copy is not known: R/paths.R does not say\n");
}

#[test]
fn a_name_that_is_no_case_is_refused() {
    let bench = with_remote();
    let (code, _, err) = steps(&bench, "fan-hum", &[]);
    assert_eq!(code, 2);
    assert_eq!(err, "ea: steps: no case cases/fan-hum/\n");
}

#[test]
fn a_record_that_describes_other_files_says_so() {
    let bench = bench("reproduce");
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["files_note"] = json!("made up: more files on the page"));
    bench.commit_all();
    bench.git(&["remote", "add", "origin", REMOTE]);
    let (code, out, err) = steps(&bench, C, &[]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains(
            "SHA-256 `31c7f8eb62619e9df155f9d99959adbb788a8d23eccfaca1bd97ff876075ec83`\n  \
             - Other files are described at https://example.org/fan-hum, not named here; ea fetches only the files above.\n"
        ),
        "{out}"
    );
}

#[test]
fn steps_refuses_an_address_that_is_not_a_web_address() {
    let bench = with_remote();
    let address = format!("file://{}/fan-hum.csv", bench.tools.root.display());
    edit(&bench.books.root, "datasets/fan-hum.json", |record| record["download_url"] = json!(address));
    let (code, _, err) = steps(&bench, C, &[]);
    assert_eq!(code, 1);
    assert_eq!(err, "ea: steps: fan-hum: rel_path has an address that is not a web address\n");
}
