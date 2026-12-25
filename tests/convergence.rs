//! Failures found by checking the types against the CRDT laws.

use constraint_crdt::geometric::run_experiment;
use constraint_crdt::*;

const NS: u64 = 1_000_000_000;

#[test]
fn equal_totals_from_different_nodes_still_sync() {
    let mut a = GossipNode::new("a");
    let mut b = GossipNode::new("b");
    a.record_satisfied(100);
    b.record_satisfied(100);
    gossip_exchange(&mut a, &mut b);
    gossip_exchange(&mut b, &mut a);
    assert_eq!(a.state.metrics.total_satisfied(), 200);
    assert_eq!(b.state.metrics.total_satisfied(), 200);
}

#[test]
fn constraint_names_are_not_run_together_in_the_state_hash() {
    let mut a = ConstraintState::new("a");
    a.add_constraint("ab");
    a.add_constraint("c");
    let mut b = a.clone();
    b.constraints = ConstraintORSet::new();
    b.constraints.add("a", "a");
    b.constraints.add("bc", "a");
    assert_ne!(StateHash::from_state(&a), StateHash::from_state(&b));
}

#[test]
fn a_written_position_survives_a_merge_with_a_fresh_node() {
    let mut a = ConstraintState::new("a");
    a.update_position((3, 0));
    let b = ConstraintState::new("b");
    a.merge(&b);
    assert_eq!(a.position.position, (3, 0));
}

#[test]
fn position_merge_is_commutative_on_exact_ties() {
    let mut a = EisensteinRegister::new((1, 0), "a");
    let mut b = EisensteinRegister::new((0, 1), "b");
    a.timestamp = 7;
    b.timestamp = 7;
    assert_eq!(a.merged(&b).position, b.merged(&a).position);
}

#[test]
fn extreme_positions_do_not_overflow() {
    let r = EisensteinRegister::new((i32::MIN, i32::MAX), "a");
    assert_eq!(r.norm, i64::MAX);
    assert_eq!(r.hex_distance(), i32::MAX);
}

#[test]
fn pn_counters_with_the_same_value_are_not_the_same_state() {
    let mut a = PNCounter::new();
    a.increment("a", 1);
    let mut b = PNCounter::new();
    b.increment("b", 1);
    assert!(a != b);
    assert!(!a.subsumes(&b));
}

#[test]
fn counters_saturate_instead_of_overflowing() {
    let mut g = ConstraintGCounter::new();
    g.record_satisfied("a", u64::MAX);
    g.record_satisfied("a", 1);
    g.record_satisfied("b", 1);
    assert_eq!(g.total_satisfied(), u64::MAX);
    assert!(g.satisfaction_rate() <= 1.0);
    let mut p = PNCounter::new();
    p.increment("a", u64::MAX);
    assert_eq!(p.value(), i64::MAX);
}

#[test]
fn a_collected_tombstone_does_not_bring_a_constraint_back() {
    let mut a = ConstraintORSet::new();
    a.add("c", "a");
    let stale = a.clone();
    let mut b = a.clone();
    b.remove("c");
    b.add("c", "b");
    a.merge(&b); // a has seen the remove of a's tag
    let mut b2 = b.clone();
    a.gc_tombstones("a", 10); // every replica has seen it
    b2.gc_tombstones("a", 10);
    b2.remove("c"); // b removes the only live add
    a.merge(&b2);
    assert!(!a.contains("c"));
    drop(stale);
}

#[test]
fn an_older_record_does_not_move_a_decay_clock_backwards() {
    let mut a = DecayCounter::new(10.0);
    a.record("x", 100.0, 10 * NS);
    let copy = a.clone();
    a.record("x", 1.0, 5 * NS); // arrives late
    let before = a.total(10 * NS);
    a.merge(&copy);
    assert_eq!(a.total(10 * NS), before, "merge dropped the late record");
}

#[test]
fn nan_and_negative_decay_values_are_ignored() {
    let mut a = DecayCounter::new(10.0);
    a.record("x", 1.0, 0);
    a.record("x", f64::NAN, 0);
    a.record("x", -5.0, 0);
    assert_eq!(a.total(0), 1.0);
    let mut z = DecayCounter::new(0.0);
    z.record("x", 1.0, 0);
    assert!(!z.total(0).is_nan());
}

#[test]
fn merging_bloom_filters_of_different_size_loses_nothing() {
    let mut small = BloomCRDT::new(10, 0.01);
    let mut big = BloomCRDT::new(1000, 0.01);
    let names: Vec<String> = (0..50).map(|i| format!("c{i}")).collect();
    for n in &names {
        big.insert(n);
    }
    small.insert("s");
    let ab = small.merged(&big);
    let ba = big.merged(&small);
    for n in names.iter().map(String::as_str).chain(["s"]) {
        assert!(ab.contains(n), "small+big lost {n}");
        assert!(ba.contains(n), "big+small lost {n}");
    }
}

#[test]
fn a_bloom_filter_with_no_bits_does_not_panic() {
    let mut b = BloomCRDT::with_params(0, 3);
    b.insert("a");
    assert!(b.contains("a"));
}

#[test]
fn merging_sketches_of_different_size_never_underestimates() {
    let mut a = SketchCRDT::with_dims(3, 8);
    let mut b = SketchCRDT::with_dims(3, 1024);
    for i in 0..50 {
        b.record(&format!("c{i}"), 9);
    }
    a.record("a", 1);
    for m in [a.merged(&b), b.merged(&a)] {
        for i in 0..50 {
            assert!(m.estimate(&format!("c{i}")) >= 9);
        }
        assert!(m.estimate("a") >= 1);
    }
    SketchCRDT::with_dims(3, 0).record("a", 1);
}

#[test]
fn clocks_that_compare_equal_are_equal() {
    assert!(VectorClock::from_node("a", 0) == VectorClock::new());
}

#[test]
fn tile_merge_is_commutative() {
    let mut a = FleetTile::new("r", "1", "from a", "a");
    let mut b = FleetTile::new("r", "1", "from b", "b");
    for t in [&mut a, &mut b] {
        t.created_at = 5;
        t.updated_at = 5;
    }
    a.tag("x");
    b.tag("y");
    let ab = a.merged(&b);
    let ba = b.merged(&a);
    assert_eq!(ab.content, ba.content);
    assert_eq!(ab.author, ba.author);
    assert_eq!(ab.tags, ba.tags);
}

#[test]
fn emerged_constraints_stay_dead() {
    let mut n = TtlCrdtNode::new("n", (0, 0));
    n.add_constraint(TtlType::Tile, 1);
    n.add_constraint(TtlType::Tile, 2);
    n.evaluate(1.0);
    n.constraints[0].created_ns = 0;
    assert_eq!(n.evaluate(1.0).len(), 1);
    n.evaluate(1.0);
    assert_eq!(n.betti, -14, "the dead constraint was counted again");
    assert_eq!(n.expired_count(), 1);
}

#[test]
fn a_satisfied_constraint_is_counted() {
    let mut n = TtlCrdtNode::new("n", (0, 0));
    n.add_constraint(TtlType::Tile, 1);
    n.constraints[0].state = TtlState::Active {
        satisfied: true,
        remaining_secs: 1.0,
    };
    n.evaluate(1.0);
    assert_eq!(n.crdt_state.metrics.total_satisfied(), 1);
}

#[test]
fn a_nan_load_does_not_make_a_constraint_immortal() {
    let mut c = ttl_crdt::TtlCrdtConstraint::new(1, TtlType::Task);
    let late = c.created_ns + 1000 * NS;
    assert!(!c.is_alive(f64::NAN, late));
}

#[test]
fn a_clock_step_backwards_does_not_overflow() {
    let mut c = ttl_crdt::TtlCrdtConstraint::new(1, TtlType::Task);
    assert!(c.is_alive(1.0, 0));
}

#[test]
fn seed_zero_still_converges() {
    let mut sim = Simulation::new(5, 0);
    for i in 0..5 {
        sim.add_constraint(i, &format!("c{i}"));
    }
    assert!(sim.run_until_converged(100).is_some());
}

#[test]
fn one_node_is_already_converged() {
    assert_eq!(Simulation::new(1, 1).run_until_converged(3), Some(1));
    run_experiment(1, 1, 3);
}

#[test]
fn a_delta_message_does_not_claim_to_change_state() {
    let mut b = GossipNode::new("b");
    let delta = DeltaTracker::new().generate("a", 5, 0, (0, 0), &["c".into()], &[]);
    let r = b.receive(&GossipMessage::Delta {
        node: "a".into(),
        delta,
        clock: VectorClock::new(),
    });
    assert!(!r.state_changed);
    assert!(!b.state.constraints.contains("c"));
}
