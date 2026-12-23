//! Runs a small simulation against a real endpoint and prints the report.
//!
//! ```text
//! CURRENT_TEST_BASE_URL=http://localhost:11434/v1 CURRENT_TEST_MODEL=llama3.1 \
//!   cargo run -p current-core --example simulate
//! ```
//!
//! `CURRENT_TEST_KIND` is `openai` (default) or `anthropic`. Set `CURRENT_TEST_API_KEY`
//! when the endpoint needs a key. Everything is stored in a temporary folder that is
//! removed at the end.
#![allow(clippy::print_stdout)]

use current_core::{
    Core, CoreOptions, Event, ExportFormat, Factor, Outcome, OutcomeKind, Population,
    ProviderDraft, ProviderKind, ProviderProbe, Segment, SimulationConfig, SimulationCreate,
    SimulationStatus, SpaceCreate,
};

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn setup(provider: String) -> SimulationConfig {
    let segment = |name: &str, description: &str| Segment {
        name: name.to_owned(),
        description: description.to_owned(),
        share: 50.0,
        ..Segment::default()
    };
    SimulationConfig {
        question: "How would residents react if the town library closed on Sundays and stayed open until 21:00 on weekdays?".to_owned(),
        context: "A town of 18,000 people with one library. The number of staff stays the same.".to_owned(),
        factors: vec![Factor {
            name: "Weekday hours".to_owned(),
            value: "9:00 to 21:00".to_owned(),
            ..Factor::default()
        }],
        population: Population {
            size: 8,
            segments: vec![
                segment("Families with children", "Visit together, mostly at the weekend."),
                segment("Working adults", "Busy until the evening on weekdays."),
            ],
        },
        outcomes: vec![
            Outcome {
                prompt: "How often would you visit?".to_owned(),
                options: ["More often", "As often as now", "Less often"].map(str::to_owned).to_vec(),
                ..Outcome::default()
            },
            Outcome {
                kind: OutcomeKind::Open,
                prompt: "What would make this work for you?".to_owned(),
                ..Outcome::default()
            },
        ],
        events: vec![Event {
            round: 2,
            content: "The library adds a monthly Sunday family day.".to_owned(),
            ..Event::default()
        }],
        rounds: 2,
        provider_id: Some(provider),
        ..SimulationConfig::default()
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url = setting("CURRENT_TEST_BASE_URL").ok_or("Set CURRENT_TEST_BASE_URL.")?;
    let kind = match setting("CURRENT_TEST_KIND").as_deref() {
        None | Some("openai") => ProviderKind::Openai,
        Some("anthropic") => ProviderKind::Anthropic,
        Some(other) => return Err(format!("CURRENT_TEST_KIND cannot be {other}.").into()),
    };
    let folder = tempfile::tempdir()?;
    let core = Core::open(folder.path(), CoreOptions::default())?;
    let provider = core.create_provider(ProviderDraft {
        name: Some("Test endpoint".to_owned()),
        kind: Some(kind),
        base_url: Some(base_url),
        default_model: setting("CURRENT_TEST_MODEL"),
        // Read from the environment, so the key is never written to disk.
        api_key_env: Some("CURRENT_TEST_API_KEY".to_owned()),
        ..ProviderDraft::default()
    })?;
    let test = core
        .test_provider(ProviderProbe {
            id: Some(provider.id.clone()),
            ..ProviderProbe::default()
        })
        .await?;
    if let Some(error) = test.error {
        return Err(error.into());
    }
    println!("{} replied in {} ms", test.model, test.latency_ms);

    let space = core.create_space(SpaceCreate {
        name: "Example".to_owned(),
        description: None,
    })?;
    let mut config = setup(provider.id);
    config.model = test.model;
    println!("About {} model calls", core.estimate(config.clone())?.calls);
    let simulation = core.create_simulation(SimulationCreate {
        space_id: space.id,
        name: "Library hours".to_owned(),
        config: Some(config),
        external_key: None,
    })?;
    core.run_simulation(&simulation.id)?;
    let done = core
        .wait(&simulation.id, |state| {
            println!(
                "{:>3.0}% {}",
                state.progress.fraction * 100.0,
                state.progress.message
            );
        })
        .await?;
    if let Some(error) = done.error {
        return Err(error.into());
    }
    if done.status == SimulationStatus::Completed {
        println!(
            "\n{}",
            core.export(&simulation.id, ExportFormat::Markdown)?.content
        );
    }
    Ok(())
}
