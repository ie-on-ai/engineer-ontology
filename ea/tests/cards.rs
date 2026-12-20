//! Optional `lists/domains.json` and `cases/<id>/card.json`: form, declaration and publish gate.

mod common;
use common::{Scratch, copy_of, ea, edit, problems_of_the_books, put, remove};
use serde_json::json;

const PUMP: &str = "cases/2026-01-05-pump-seal";
const PRESS: &str = "cases/2026-01-12-press-drift";
const OVEN: &str = "cases/2026-01-20-oven-ramp";
const OK: &str = "books ok (2 done, 1 in progress)\n";
const MISSING_USE: &str = "ontology.json: uses: none checks the domain of cases/*/card.json against lists/domains.json";

fn domains_list() -> serde_json::Value {
    json!([
        {
            "id": "fluid-handling",
            "title": "Fluid handling",
            "ko": "유체 이송",
            "en": "Fluid handling",
            "means": "made-up domain for pumps and seals"
        },
        {
            "id": "metal-forming",
            "title": "Metal forming",
            "ko": "금속 성형",
            "en": "Metal forming",
            "means": "made-up domain for presses"
        }
    ])
}

fn pump_card() -> serde_json::Value {
    json!({
        "domain": "fluid-handling",
        "parts": {
            "ko": ["원심 펌프", "기계식 씰"],
            "en": ["centrifugal pump", "mechanical seal"]
        },
        "mechanism": {
            "ko": "씰 마모로 누설이 커진다",
            "en": "seal wear increases leakage"
        }
    })
}

fn press_card() -> serde_json::Value {
    json!({
        "domain": "metal-forming",
        "parts": {
            "ko": ["유압 프레스"],
            "en": ["hydraulic press"]
        },
        "mechanism": {
            "ko": "유온 상승으로 스트로크가 느려진다",
            "en": "warmer oil slows the stroke"
        }
    })
}

fn put_json(s: &Scratch, rel: &str, body: &serde_json::Value) {
    put(&s.root, rel, &(serde_json::to_string_pretty(body).unwrap() + "\n"));
}

/// Clears to publish the datasets of the press case that are not cleared in the fixture.
fn clear_to_publish(s: &Scratch) {
    for record in ["press-a", "press-b"] {
        edit(&s.root, &format!("datasets/{record}.json"), |v| {
            v["publish"] = json!({"decision": "yes", "date": "2026-12-08"});
        });
    }
}

/// Gives the copy `lists/domains.json`, its declaration (with the done-case `when`), and two cards.
/// Every dataset the two carded cases read is cleared to publish.
fn with_cards(s: &Scratch) {
    clear_to_publish(s);
    put_json(s, "lists/domains.json", &domains_list());
    edit(&s.root, "ontology.json", |v| {
        v["lists"].as_array_mut().unwrap().push(json!({"name": "domains", "file": "lists/domains.json", "ids": "[].id"}));
        v["uses"].as_array_mut().unwrap().push(json!({
            "files": "cases/*/card.json",
            "field": "domain",
            "list": "domains",
            "when": {"file": "case.json", "field": "status", "equals": "done"}
        }));
    });
    put_json(s, &format!("{PUMP}/card.json"), &pump_card());
    put_json(s, &format!("{PRESS}/card.json"), &press_card());
}

#[test]
fn a_repo_without_domains_or_cards_is_ok() {
    let s = copy_of("books");
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn cards_and_domains_in_good_form_leave_the_books_ok() {
    let s = copy_of("books");
    clear_to_publish(&s);
    let before: Vec<_> =
        [&["counts"][..], &["counts", "--json"], &["records"], &["write", "--check"]].iter().map(|a| ea(&s.root, a)).collect();
    with_cards(&s);
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
    let after: Vec<_> =
        [&["counts"][..], &["counts", "--json"], &["records"], &["write", "--check"]].iter().map(|a| ea(&s.root, a)).collect();
    assert_eq!(before, after);

    // Optional per done case: removing one done case's card.json still leaves the books ok.
    remove(&s.root, &format!("{PRESS}/card.json"));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn an_unconditional_declared_use_also_covers_card_domains() {
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "cases/*/card.json" {
                u.as_object_mut().unwrap().remove("when");
            }
        }
    });
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn the_card_of_an_unfinished_case_is_not_opened() {
    let s = copy_of("books");
    with_cards(&s);
    put(&s.root, &format!("{OVEN}/card.json"), "{ not json");
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));

    // Even when ontology.json checks cases/*/card.json without a `when`, unfinished cases are skipped.
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "cases/*/card.json" {
                u.as_object_mut().unwrap().remove("when");
            }
        }
    });
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn the_list_of_domains_is_read_strictly_when_present() {
    let f = "lists/domains.json";
    let with_entry = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut d = domains_list();
        change(&mut d[0]);
        d
    };
    let cases: Vec<(serde_json::Value, String)> = vec![
        (json!({}), format!("{f}: file: must be a JSON list")),
        (with_entry(&|e| e["extra"] = json!(1)), format!("{f}: [0].extra: unknown field")),
        (
            with_entry(&|e| {
                e.as_object_mut().unwrap().remove("ko");
            }),
            format!("{f}: [0].ko: missing"),
        ),
        (with_entry(&|e| e["id"] = json!(" ")), format!("{f}: [0].id: is blank")),
        (with_entry(&|e| e["title"] = json!("")), format!("{f}: [0].title: is blank")),
        (with_entry(&|e| e["ko"] = json!("  ")), format!("{f}: [0].ko: is blank")),
        (with_entry(&|e| e["en"] = json!("")), format!("{f}: [0].en: is blank")),
        (with_entry(&|e| e["means"] = json!(" ")), format!("{f}: [0].means: is blank")),
        (with_entry(&|e| e["en"] = json!(3)), format!("{f}: [0].en: must be text, found 3")),
    ];
    for (body, want) in cases {
        let s = copy_of("books");
        put_json(&s, f, &body);
        assert_eq!(problems_of_the_books(&s.root), vec![want], "{body}");
    }

    // Duplicate ids are checked through ontology.json when the list reads cleanly.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, f, |v| {
        let first = v[0].clone();
        v.as_array_mut().unwrap().push(first);
    });
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{f}: [2].id: \"fluid-handling\" is already used")]);
}

#[test]
fn each_rule_of_card_form_is_a_problem() {
    let rel = format!("{PUMP}/card.json");
    let with = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut c = pump_card();
        change(&mut c);
        c
    };
    let cases: Vec<(serde_json::Value, String)> = vec![
        (json!([]), format!("{rel}: file: must be a JSON object")),
        (with(&|c| c["extra"] = json!(true)), format!("{rel}: extra: unknown field")),
        (
            with(&|c| {
                c.as_object_mut().unwrap().remove("domain");
            }),
            format!("{rel}: domain: missing"),
        ),
        (with(&|c| c["domain"] = json!(" ")), format!("{rel}: domain: is blank")),
        (with(&|c| c["domain"] = json!(7)), format!("{rel}: domain: must be text, found 7")),
        (with(&|c| c["parts"] = json!([])), format!("{rel}: parts: must be an object, found []")),
        (with(&|c| c["parts"]["ja"] = json!(["x"])), format!("{rel}: parts.ja: unknown field")),
        (
            with(&|c| {
                c["parts"].as_object_mut().unwrap().remove("ko");
            }),
            format!("{rel}: parts.ko: missing"),
        ),
        (with(&|c| c["parts"]["ko"] = json!([])), format!("{rel}: parts.ko: is empty")),
        (with(&|c| c["parts"]["en"] = json!([])), format!("{rel}: parts.en: is empty")),
        (with(&|c| c["parts"]["ko"] = json!(["펌프", " "])), format!("{rel}: parts.ko[1]: is blank")),
        (with(&|c| c["parts"]["en"] = json!(["pump", 2])), format!("{rel}: parts.en[1]: must be text, found 2")),
        (with(&|c| c["parts"]["en"] = json!(["centrifugal pump"])), format!("{rel}: parts: ko has 2 items, en has 1")),
        (with(&|c| c["parts"]["ko"] = json!(["원심 펌프"])), format!("{rel}: parts: ko has 1 item, en has 2")),
        (with(&|c| c["mechanism"] = json!("x")), format!("{rel}: mechanism: must be an object, found \"x\"")),
        (with(&|c| c["mechanism"]["ja"] = json!("x")), format!("{rel}: mechanism.ja: unknown field")),
        (
            with(&|c| {
                c["mechanism"].as_object_mut().unwrap().remove("en");
            }),
            format!("{rel}: mechanism.en: missing"),
        ),
        (with(&|c| c["mechanism"]["ko"] = json!("")), format!("{rel}: mechanism.ko: is blank")),
        (with(&|c| c["mechanism"]["en"] = json!("  ")), format!("{rel}: mechanism.en: is blank")),
    ];
    for (body, want) in cases {
        let s = copy_of("books");
        with_cards(&s);
        put_json(&s, &rel, &body);
        assert_eq!(problems_of_the_books(&s.root), vec![want], "{body}");
    }
}

#[test]
fn a_domain_off_the_list_is_found_through_the_declaration() {
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, &format!("{PUMP}/card.json"), |v| v["domain"] = json!("optics"));
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{PUMP}/card.json: domain: \"optics\" is not on lists/domains.json")]);

    // A faulty card is skipped by the declaration check so one mistake gives one line.
    edit(&s.root, &format!("{PUMP}/card.json"), |v| v["mechanism"]["ko"] = json!(""));
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{PUMP}/card.json: mechanism.ko: is blank")]);
}

#[test]
fn cards_need_the_list_of_domains() {
    let s = copy_of("books");
    with_cards(&s);
    remove(&s.root, "lists/domains.json");
    let lines = problems_of_the_books(&s.root);
    assert_eq!(lines, vec!["lists/domains.json: file: missing".to_string()]);

    let s = copy_of("books");
    with_cards(&s);
    remove(&s.root, "lists");
    remove(&s.root, "ontology.json");
    let lines = problems_of_the_books(&s.root);
    assert!(lines.contains(&"lists/domains.json: file: missing".to_string()), "{lines:?}");
}

#[test]
fn without_the_declared_use_card_domains_are_not_lost() {
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "ontology.json", |v| {
        v["uses"].as_array_mut().unwrap().retain(|u| u["files"] != "cases/*/card.json");
    });
    assert_eq!(problems_of_the_books(&s.root), vec![MISSING_USE.to_string()]);

    // A condition other than done cases in case.json does not cover done cases' cards.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "ontology.json", |v| {
        for u in v["uses"].as_array_mut().unwrap() {
            if u["files"] == "cases/*/card.json" {
                u["when"] = json!({"file": "case.json", "field": "status", "equals": "testing"});
            }
        }
    });
    assert_eq!(problems_of_the_books(&s.root), vec![MISSING_USE.to_string()]);

    // Without any card.json on a done case, the guard is silent.
    let s = copy_of("books");
    put_json(&s, "lists/domains.json", &domains_list());
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn publish_gate_lets_only_a_yes_through() {
    // A dataset still undecided is not cleared to publish.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "datasets/press-a.json", |v| v["publish"] = json!({"decision": "undecided"}));
    assert_eq!(
        problems_of_the_books(&s.root),
        vec![format!("{PRESS}/card.json: file: dataset \"press-a\" has publish decision undecided")]
    );

    // Nor is a dataset with no decision at all.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "datasets/press-b.json", |v| {
        v.as_object_mut().unwrap().remove("publish");
    });
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{PRESS}/card.json: file: dataset \"press-b\" has no publish decision")]);

    // Without a card, neither is a problem.
    remove(&s.root, &format!("{PRESS}/card.json"));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));
}

#[test]
fn publish_gate_refuses_a_card_whose_dataset_has_decision_no() {
    // Primary dataset in case.json has publish decision no.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "datasets/pump-a.json", |v| {
        v["publish"] = json!({"decision": "no", "date": "2026-12-06"});
    });
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{PUMP}/card.json: file: dataset \"pump-a\" has publish decision no")]);

    // Without card.json on that case, publish decision no is allowed.
    remove(&s.root, &format!("{PUMP}/card.json"));
    assert_eq!(ea(&s.root, &["check"]), (0, OK.to_string(), String::new()));

    // Secondary dataset in reads.json has publish decision no.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "datasets/press-b.json", |v| {
        v["publish"] = json!({"decision": "no", "date": "2026-12-06"});
    });
    assert_eq!(problems_of_the_books(&s.root), vec![format!("{PRESS}/card.json: file: dataset \"press-b\" has publish decision no")]);

    // Even when card.json has a form error, the publish gate still reports on cases with card.json.
    let s = copy_of("books");
    with_cards(&s);
    edit(&s.root, "datasets/pump-a.json", |v| {
        v["publish"] = json!({"decision": "no", "date": "2026-12-06"});
    });
    edit(&s.root, &format!("{PUMP}/card.json"), |v| v["extra"] = json!(1));
    assert_eq!(
        problems_of_the_books(&s.root),
        vec![
            format!("{PUMP}/card.json: extra: unknown field"),
            format!("{PUMP}/card.json: file: dataset \"pump-a\" has publish decision no"),
        ]
    );
}
