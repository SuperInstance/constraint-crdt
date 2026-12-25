//! The CRDT laws on every small state, and replicas under random delivery,
//! checked against states compared field by field and a brute-force model.

use constraint_crdt::simulation::SimRng;
use constraint_crdt::*;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// JSON with arrays sorted, so hash sets compare by content. Independent of
/// the crate's own `PartialEq`.
fn canon<T: Serialize>(x: &T) -> Value {
    fn sort(v: &mut Value) {
        match v {
            Value::Array(a) => {
                a.iter_mut().for_each(sort);
                a.sort_by_key(|e| e.to_string());
            }
            Value::Object(o) => o.values_mut().for_each(sort),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(x).unwrap();
    sort(&mut v);
    v
}

/// Commutative, associative and idempotent over every pair and triple.
fn laws<T: Merge, C: PartialEq + std::fmt::Debug>(states: &[T], key: impl Fn(&T) -> C) {
    for a in states {
        assert_eq!(key(&a.merged(a)), key(a), "idempotence: {a:?}");
        for b in states {
            let ab = a.merged(b);
            assert_eq!(key(&ab), key(&b.merged(a)), "commutativity: {a:?} {b:?}");
            assert_eq!(key(&ab.merged(a)), key(&ab), "absorbs: {a:?} {b:?}");
            for c in states {
                assert_eq!(
                    key(&ab.merged(c)),
                    key(&a.merged(&b.merged(c))),
                    "associativity: {a:?} {b:?} {c:?}"
                );
            }
        }
    }
}

/// All states reachable in a few steps: local ops on replicas and merges.
fn reachable<T: Merge, C: PartialEq>(
    start: Vec<T>,
    ops: &[&dyn Fn(&mut T)],
    steps: usize,
    cap: usize,
    key: impl Fn(&T) -> C,
) -> Vec<T> {
    let mut all = start;
    for _ in 0..steps {
        let old = all.clone();
        let mut next = Vec::new();
        for s in &old {
            for op in ops {
                let mut t = s.clone();
                op(&mut t);
                next.push(t);
            }
            for o in &old {
                next.push(s.merged(o));
            }
        }
        for t in next {
            let k = key(&t);
            if !all.iter().any(|x| key(x) == k) {
                all.push(t);
            }
        }
    }
    let stride = (all.len() / cap).max(1);
    all.into_iter().step_by(stride).take(cap).collect()
}

#[test]
fn counter_laws() {
    let g = reachable(
        vec![ConstraintGCounter::new()],
        &[
            &|c| c.record_satisfied("a", 1),
            &|c| c.record_satisfied("b", 2),
            &|c| c.record_violations("a", 1),
            &|c| c.record_satisfied("b", 0),
        ],
        3,
        60,
        canon,
    );
    laws(&g, canon);
    let p = reachable(
        vec![PNCounter::new()],
        &[&|c| c.increment("a", 1), &|c| c.increment("b", 1), &|c| {
            c.decrement("a", 1)
        }],
        3,
        60,
        canon,
    );
    laws(&p, canon);
}

/// Each replica adds only under its own name, as the OR-Set requires.
fn orset_states() -> Vec<ConstraintORSet> {
    let mut out = vec![ConstraintORSet::new()];
    for node in ["a", "b"] {
        let mut s = ConstraintORSet::new();
        for step in 0..3 {
            s.add(if step == 1 { "y" } else { "x" }, node);
            out.push(s.clone());
            let mut r = s.clone();
            r.remove("x");
            out.push(r);
        }
    }
    let base = out.clone();
    for a in &base {
        for b in &base {
            let mut m = a.merged(b);
            out.push(m.clone());
            m.remove("x");
            out.push(m);
        }
    }
    let mut seen = Vec::new();
    out.retain(|s| {
        let k = canon(s);
        let new = !seen.contains(&k);
        seen.push(k);
        new
    });
    let stride = (out.len() / 70).max(1);
    out.into_iter().step_by(stride).collect()
}

#[test]
fn orset_laws() {
    laws(&orset_states(), canon);
}

#[test]
fn clock_and_register_laws() {
    let mut registers = Vec::new();
    for position in [(0, 0), (1, 0), (0, 1), (2, 1)] {
        for timestamp in [0, 1, 2] {
            for node in ["a", "b"] {
                let mut r = EisensteinRegister::new(position, node);
                r.timestamp = timestamp;
                registers.push(r);
            }
        }
    }
    laws(&registers, canon);

    let mut clocks = Vec::new();
    for a in 0..3 {
        for b in 0..3 {
            let mut c = VectorClock::from_node("a", a);
            c.merge(&VectorClock::from_node("b", b));
            clocks.push(c);
        }
    }
    for x in &clocks {
        for y in &clocks {
            let mut xy = x.clone();
            xy.merge(y);
            let mut yx = y.clone();
            yx.merge(x);
            assert!(xy == yx);
            for z in &clocks {
                let mut left = xy.clone();
                left.merge(z);
                let mut yz = y.clone();
                yz.merge(z);
                let mut right = x.clone();
                right.merge(&yz);
                assert!(left == right);
            }
        }
    }
}

#[test]
fn bloom_and_sketch_laws() {
    let mut blooms = Vec::new();
    let mut sketches = Vec::new();
    for (m, k) in [(64, 2), (128, 2), (64, 3), (0, 0)] {
        for names in [&[][..], &["a"], &["b"], &["a", "c"]] {
            let mut f = BloomCRDT::with_params(m, k);
            let mut s = SketchCRDT::with_dims(k, m);
            for n in names {
                f.insert(n);
                s.record(n, 1);
            }
            blooms.push(f);
            sketches.push(s);
        }
    }
    laws(&blooms, canon);
    laws(&sketches, canon);
}

#[test]
fn decay_laws() {
    let states = reachable(
        vec![DecayCounter::new(1.0), DecayCounter::new(1.0)],
        &[
            &|c| c.record("a", 1.0, 1),
            &|c| c.record("a", 2.0, 1_000_000_000),
            &|c| c.record("b", 1.0, 0),
        ],
        2,
        40,
        |c| canon(c)["accumulators"].clone(),
    );
    laws(&states, |c| canon(c)["accumulators"].clone());
}

#[test]
fn composite_and_tile_laws() {
    let states = reachable(
        vec![ConstraintState::new("a")],
        &[
            &|s| s.add_constraint("x"),
            &|s| s.remove_constraint("x"),
            &|s| s.record_satisfied(1),
            &|s| s.update_position((1, 0)),
        ],
        2,
        30,
        data,
    );
    laws(&states, data);

    let mut tiles = Vec::new();
    for (content, author, at) in [("p", "a", 1), ("q", "b", 1), ("r", "a", 2), ("s", "b", 0)] {
        let mut t = FleetTile::new("room", "1", content, author);
        t.created_at = at;
        t.updated_at = at;
        t.tag(content);
        t.tag("z");
        t.constraints.add(content, author);
        tiles.push(t);
    }
    laws(&tiles, canon);
}

/// `node_id` is the replica's own name and is not merged.
fn data(s: &ConstraintState) -> Value {
    let mut v = canon(s);
    v.as_object_mut().unwrap().remove("node_id");
    v
}

/// Replicas do random operations and exchange states that may be old,
/// repeated or out of order. The model keeps, for each replica, the adds and
/// removes it has seen.
#[test]
fn replicas_agree_with_a_brute_force_model() {
    #[derive(Clone, Default)]
    struct Model {
        added: BTreeSet<(&'static str, usize)>,
        removed: BTreeSet<usize>,
        satisfied: [u64; 3],
    }
    impl Model {
        fn join(&mut self, o: &Model) {
            self.added.extend(o.added.iter().copied());
            self.removed.extend(o.removed.iter().copied());
            for i in 0..3 {
                self.satisfied[i] = self.satisfied[i].max(o.satisfied[i]);
            }
        }
        fn live(&self) -> BTreeSet<&'static str> {
            self.added
                .iter()
                .filter(|(_, tag)| !self.removed.contains(tag))
                .map(|(name, _)| *name)
                .collect()
        }
    }
    fn check(s: &ConstraintState, m: &Model) {
        let mut names = s.constraints.active_constraints();
        names.sort();
        assert_eq!(names, m.live().into_iter().collect::<Vec<_>>());
        assert_eq!(s.metrics.total_satisfied(), m.satisfied.iter().sum::<u64>());
    }

    let ids = ["a", "b", "c"];
    for seed in 1..400 {
        let mut rng = SimRng::new(seed);
        let mut pick = |n: u64| (rng.next_u64() % n) as usize;
        let mut replicas: Vec<_> = ids
            .iter()
            .map(|id| (ConstraintState::new(id), Model::default()))
            .collect();
        let mut wire: Vec<(ConstraintState, Model)> = Vec::new();
        let mut tags = 0;
        for _ in 0..40 {
            let i = pick(3);
            let name = ["x", "y"][pick(2)];
            match pick(6) {
                0 => {
                    replicas[i].0.add_constraint(name);
                    replicas[i].1.added.insert((name, tags));
                    tags += 1;
                }
                1 => {
                    replicas[i].0.remove_constraint(name);
                    let m = &mut replicas[i].1;
                    let seen: Vec<_> = m.added.iter().filter(|a| a.0 == name).collect();
                    m.removed.extend(seen.iter().map(|a| a.1));
                }
                2 => {
                    replicas[i].0.record_satisfied(1);
                    replicas[i].1.satisfied[i] += 1;
                }
                3 => replicas[i]
                    .0
                    .update_position((pick(3) as i32, pick(3) as i32)),
                4 => wire.push(replicas[i].clone()),
                _ if !wire.is_empty() => {
                    let msg = wire[pick(wire.len() as u64)].clone();
                    replicas[i].0.merge(&msg.0);
                    replicas[i].1.join(&msg.1);
                }
                _ => {}
            }
            check(&replicas[i].0, &replicas[i].1);
        }
        // Deliver everything, in two different orders.
        let finals: Vec<_> = replicas.clone();
        for (i, (state, model)) in replicas.iter_mut().enumerate() {
            for k in 0..3 {
                let (s, m) = &finals[(i + k) % 3];
                state.merge(s);
                state.merge(s);
                model.join(m);
            }
            check(state, model);
        }
        for (state, _) in &replicas[1..] {
            assert_eq!(data(state), data(&replicas[0].0), "seed {seed}");
            assert_eq!(
                StateHash::from_state(state),
                StateHash::from_state(&replicas[0].0)
            );
        }
    }
}

/// The count-min estimate against an exact count, on one replica.
#[test]
fn sketch_against_exact_counts() {
    let mut rng = SimRng::new(1);
    let (eps, delta) = (0.01, 0.01);
    let mut sketch = SketchCRDT::new(eps, delta);
    let mut exact = std::collections::HashMap::new();
    for _ in 0..50_000 {
        let name = format!("c{}", rng.next_u64() % 2000);
        sketch.record(&name, 1);
        *exact.entry(name).or_insert(0u64) += 1;
    }
    let bound = (eps * sketch.total() as f64) as u64;
    let mut over = 0;
    for (name, &n) in &exact {
        let e = sketch.estimate(name);
        assert!(e >= n);
        over += usize::from(e - n > bound);
    }
    assert!((over as f64) <= delta * exact.len() as f64, "{over}");
}
