use super::*;
use crate::display::feature::{gamma_of, with_gamma};

/// Changes real monitors for about a second and puts everything back:
/// `SCREENLUT_LIVE=<empty folder> cargo test live_changes -- --ignored --nocapture`
#[test]
#[ignore = "writes to the connected monitors"]
fn live_changes_go_in_and_come_back() {
    let folder = std::env::var("SCREENLUT_LIVE").expect("SCREENLUT_LIVE names a folder");
    let store = Arc::new(Mutex::new(Store::in_folder(
        folder.into(),
        std::time::UNIX_EPOCH,
    )));
    let all: Vec<_> = crate::display::targets::list()
        .into_iter()
        .map(|target| (target, store.clone()))
        .map(|(target, store)| std::thread::spawn(move || live(target, store)))
        .collect();
    let failed: Vec<_> = all.into_iter().flat_map(|t| t.join().unwrap()).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

fn live(target: Target, store: Arc<Mutex<Store>>) -> Vec<String> {
    let mut failed = Vec::new();
    let name = target.name.clone();
    let key = target.key.clone();
    let mut line = Line {
        hold: Arc::default(),
        target,
        store: store.clone(),
        tell: |_| {},
        queue: Queue::new(std::sync::mpsc::channel().1),
        known: BTreeMap::new(),
        complete: false,
    };
    line.read_all();
    let before = line.known.clone();
    println!("{name}: {} settings", before.len());
    if before.is_empty() && !line.target.laptop {
        failed.push(format!("{name} gave no answer"));
    }
    for (feature, c) in &before {
        println!("  {feature:?} {} of {}", c.value, c.max);
    }
    let other = |c: &Control, step| match c.value >= step {
        true => c.value - step,
        false => c.value + step,
    };
    let all: &[Feature] = &[
        Feature::Brightness,
        Feature::Gamma,
        Feature::BlackBoost,
        Feature::Overdrive,
        Feature::BlueLight,
    ];
    // Elsewhere only the one setting that every monitor has
    let some = if key.contains("#ACR") { all } else { &all[..1] };
    for feature in some {
        let Some(old) = before.get(feature) else {
            continue;
        };
        let new = match feature {
            Feature::Brightness => other(old, 5),
            Feature::Gamma if gamma_of(old.value) == Some(220) => with_gamma(old.value, 240),
            Feature::Gamma => with_gamma(old.value, 220),
            _ => other(old, 1),
        };
        line.set(*feature, new);
        let got = line.now_for_sure(*feature);
        std::thread::sleep(Duration::from_secs(1));
        let saved = store.lock().unwrap().to_restore(&key, true);
        line.restore(&saved);
        let back = line.now_for_sure(*feature);
        println!(
            "  {feature:?}: {} -> {new}, got {got:?}, back {back:?}",
            old.value
        );
        if got != Some(new) || back != Some(old.value) {
            failed.push(format!("{name} {feature:?}"));
        }
    }
    // The way of a profile: several values at once, and back
    let some: Vec<_> = [Feature::Brightness, Feature::Gamma]
        .iter()
        .filter(|f| some.contains(f) && before.contains_key(f))
        .map(|f| match (f, before[f]) {
            (Feature::Brightness, c) => (*f, other(&c, 5)),
            (_, c) if gamma_of(c.value) == Some(220) => (*f, with_gamma(c.value, 240)),
            (_, c) => (*f, with_gamma(c.value, 220)),
        })
        .collect();
    line.apply(&some);
    for (feature, value) in &some {
        if line.now_for_sure(*feature) != Some(*value) {
            failed.push(format!("{name}: a profile can't set {feature:?}"));
        }
    }
    println!("  profile {some:?}");
    let saved = store.lock().unwrap().to_restore(&key, true);
    line.restore(&saved);
    for (feature, old) in &before {
        let now = line.known.get(feature).map(|c| c.value);
        if now != Some(old.value) {
            failed.push(format!(
                "{name} {feature:?} was {} and is {now:?}",
                old.value
            ));
        }
    }
    failed
}

/// A profile, a reset and the profile again, each while everything is still being read. Changes
/// brightness, contrast and gamma a little and puts them back:
/// `SCREENLUT_LIVE=<empty folder> cargo test live_a_profile -- --ignored --nocapture`
#[test]
#[ignore = "writes to the connected monitors"]
fn live_a_profile_does_not_wait_for_reading() {
    use std::sync::mpsc::channel;
    let folder = std::env::var("SCREENLUT_LIVE").expect("SCREENLUT_LIVE names a folder");
    for (i, target) in crate::display::targets::list().into_iter().enumerate() {
        let folder = std::path::Path::new(&folder).join(i.to_string());
        std::fs::create_dir_all(&folder).unwrap();
        let store = Store::in_folder(folder, std::time::UNIX_EPOCH);
        let store = Arc::new(Mutex::new(store));
        let (name, display) = (target.name.clone(), target.display.clone());
        let now = |feature| {
            let handles = Handles::open(&display)?;
            read_twice(&handles.only()?, feature).map(|c| c.value)
        };
        let all = [Feature::Brightness, Feature::Contrast, Feature::Gamma];
        let old: Vec<_> = all
            .into_iter()
            .filter_map(|f| now(f).map(|v| (f, v)))
            .collect();
        let new: Vec<_> = old
            .iter()
            .map(|(f, v)| match f {
                Feature::Gamma if gamma_of(*v) == Some(220) => (*f, with_gamma(*v, 240)),
                Feature::Gamma => (*f, with_gamma(*v, 220)),
                _ if *v >= 6 => (*f, v - 6),
                _ => (*f, v + 6),
            })
            .collect();
        let (jobs, inbox) = channel();
        let keep = Arc::clone(&store);
        let thread = std::thread::spawn(move || run(target, keep, Arc::default(), inbox, |_| {}));
        let reached = |what: &str, wanted: &[(Feature, i32)]| {
            let start = Instant::now();
            while !wanted.iter().all(|(f, v)| now(*f) == Some(*v)) {
                assert!(start.elapsed() < Duration::from_secs(30), "{name}: {what}");
            }
            println!("{name}: {what} after {:?}", start.elapsed());
        };
        jobs.send(Job::Read).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        jobs.send(Job::Apply(new.clone())).unwrap();
        reached("profile", &new);
        jobs.send(Job::Restore(Vec::new())).unwrap();
        reached("reset", &old);
        jobs.send(Job::Apply(new.clone())).unwrap();
        reached("profile again", &new);
        // Right after each other, as with two quick clicks
        jobs.send(Job::Apply(new.clone())).unwrap();
        jobs.send(Job::Restore(Vec::new())).unwrap();
        reached("quick reset", &old);
        drop(jobs);
        thread.join().unwrap();
        assert!(old.iter().all(|(f, v)| now(*f) == Some(*v)), "{name}");
    }
}
