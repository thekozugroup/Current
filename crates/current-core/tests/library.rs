//! The lists of spaces and simulations, and what changed in them.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use common::{Fault, Lab, options, send};
use current_core::Core;
use serde_json::{Value, json};

/// The lists as an interface keeps them.
struct Copy {
    version: Value,
    spaces: Value,
    simulations: Vec<Value>,
}

impl Copy {
    async fn new(lab: &Lab) -> Self {
        let mut copy = Self {
            version: Value::Null,
            spaces: Value::Null,
            simulations: Vec::new(),
        };
        assert_eq!(copy.read(lab).await["whole"], true);
        copy
    }

    /// Reads what changed, puts it in, and checks that the result is what the whole lists are.
    async fn read(&mut self, lab: &Lab) -> Value {
        let news = lab
            .call("library/read", json!({"since": self.version}))
            .await;
        self.version = news["version"].clone();
        if !news["spaces"].is_null() {
            self.spaces = news["spaces"].clone();
        }
        if news["whole"] == true {
            self.simulations.clear();
        }
        for new in news["simulations"].as_array().unwrap() {
            self.simulations.retain(|known| known["id"] != new["id"]);
            self.simulations.push(new.clone());
        }
        let mut expected = lab.call("simulations/list", json!({})).await;
        for list in [&mut self.simulations, expected.as_array_mut().unwrap()] {
            list.sort_by_key(|one| one["id"].to_string());
        }
        assert_eq!(json!(self.simulations), expected);
        assert_eq!(self.spaces, lab.call("spaces/list", json!({})).await);
        news
    }
}

fn count(news: &Value) -> usize {
    news["simulations"].as_array().unwrap().len()
}

/// Whatever is done, also by another program, the next answer has it and nothing else.
#[tokio::test(flavor = "multi_thread")]
async fn only_what_changed_is_read_again() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let other = Core::open(lab.dir.path(), options()).unwrap();
    let first = lab.create(lab.config()).await;
    let second = lab.create(lab.config()).await;
    let mut copy = Copy::new(&lab).await;
    let nothing = copy.read(&lab).await;
    assert_eq!(
        (nothing["whole"].clone(), count(&nothing)),
        (json!(false), 0)
    );
    assert_eq!(nothing["spaces"], Value::Null);

    let made = lab
        .call("simulations/duplicate", json!({"id": first}))
        .await;
    let news = copy.read(&lab).await;
    assert_eq!((count(&news), news["whole"].clone()), (1, json!(false)));
    assert_eq!(news["simulations"][0]["id"], made["id"]);
    // Its space has one more in it.
    assert_eq!(news["spaces"][0]["simulationCount"], 3);

    send(
        &other,
        "simulations/update",
        json!({"id": second, "name": "Later"}),
    )
    .await
    .unwrap();
    assert_eq!(count(&copy.read(&lab).await), 1);
    // A copy says what its original is called.
    lab.call("simulations/update", json!({"id": first, "name": "Autumn"}))
        .await;
    assert_eq!(count(&copy.read(&lab).await), 2);

    lab.call(
        "spaces/update",
        json!({"id": lab.space, "name": "Corner cafe"}),
    )
    .await;
    let news = copy.read(&lab).await;
    assert_eq!((count(&news), news["spaces"].is_array()), (0, true));

    // A run goes on in the list, and nothing else comes with it.
    lab.finish(&first).await;
    let news = copy.read(&lab).await;
    assert_eq!(count(&news), 1);
    assert_eq!(news["simulations"][0]["status"], "completed");
    assert!(news["simulations"][0]["headline"].is_object());

    lab.call("simulations/delete", json!({"id": second})).await;
    assert_eq!(copy.read(&lab).await["whole"], true);
    lab.call("spaces/create", json!({"name": "Empty"})).await;
    copy.read(&lab).await;
    lab.call("spaces/delete", json!({"id": lab.space})).await;
    let news = copy.read(&lab).await;
    assert_eq!((count(&news), news["whole"].clone()), (0, json!(true)));

    // A version from another database, or none at all, gets everything.
    for since in ["999999", "-1", "yesterday", ""] {
        let news = lab.call("library/read", json!({"since": since})).await;
        assert_eq!(news["whole"], true, "{since}");
    }
}

/// The interface asks every two seconds during a run.
#[tokio::test(flavor = "multi_thread")]
async fn an_unchanged_list_costs_next_to_nothing() {
    let lab = Lab::new("openai", Fault::None, 0).await;
    let first = lab.create(lab.config()).await;
    let db = rusqlite::Connection::open(lab.dir.path().join("current.db")).unwrap();
    db.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
         INSERT INTO simulations (id, space_id, name, status, config, progress, usage, created_at, updated_at)
         SELECT 'more' || i, space_id, name, status, config, progress, usage, created_at, updated_at
         FROM simulations, n WHERE id = ?1",
        [&first],
    )
    .unwrap();
    let whole = lab.call("library/read", json!({})).await;
    assert_eq!(count(&whole), 1001);
    let fastest = async |body: Value| {
        let mut times = Vec::new();
        let mut size = 0;
        for _ in 0..10 {
            let begun = Instant::now();
            let answer = lab.core.dispatch("library/read", &body.to_string()).await;
            times.push(begun.elapsed());
            size = answer.unwrap().len();
        }
        (times.into_iter().min().unwrap_or(Duration::MAX), size)
    };
    let (all, all_size) = fastest(json!({})).await;
    let (none, none_size) = fastest(json!({"since": whole["version"]})).await;
    assert!(
        none_size < 100 && all_size > 400_000,
        "{none_size} {all_size}"
    );
    assert!(none * 10 < all, "{none:?} of {all:?}");
}
