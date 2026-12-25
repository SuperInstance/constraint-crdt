//! # Constraint-CRDT
//!
//! CRDT-backed constraint states for distributed fleet consensus.
//!
//! ## Core insight
//!
//! CRDTs satisfy three algebraic laws (commutative, associative, idempotent).
//! Constraint satisfaction requires closure under lattice operations.
//! These are THE SAME algebraic structure — a semilattice.
//!
//! ## Modules
//!
//! - `merge` — The semilattice join trait (C/A/I laws)
//! - `state` — Composite CRDT: all sub-CRDTs in one mergeable unit
//! - `counter` — G-Counter: distributed satisfaction counting
//! - `pncounter` — PN-Counter: positive/negative counting
//! - `orset` — OR-Set: add-wins constraint tracking
//! - `eisenstein` — Lattice positions as LWW registers (lower norm wins)
//! - `tile` — PLATO tiles as mergeable CRDTs
//! - `vclock` — Vector clocks for causal ordering
//! - `delta` — Delta-state CRDTs (send only changes)
//! - `merkle` — State hashes for efficient sync detection
//! - `gossip` — Anti-entropy gossip protocol
//! - `simulation` — Deterministic network simulation
//! - `plato` — HTTP client for PLATO server (feature-gated)

pub mod bloom;
pub mod counter;
pub mod decay;
pub mod delta;
pub mod eisenstein;
pub mod geometric;
pub mod gossip;
pub mod merge;
pub mod merkle;
pub mod orset;
#[cfg(feature = "plato")]
pub mod plato;
pub mod pncounter;
pub mod simulation;
pub mod sketch;
pub mod state;
pub mod tile;
pub mod ttl_crdt;
pub mod vclock;

pub use bloom::BloomCRDT;
pub use decay::{DecayConstraintState, DecayCounter};
pub use geometric::{GeometricNode, GossipExperiment as GeometricExperiment};
pub use sketch::SketchCRDT;
pub use ttl_crdt::{EmergenceEvent, TtlCrdtConstraint, TtlCrdtNode, TtlState, TtlType};

pub use counter::ConstraintGCounter;
pub use delta::{ConstraintDelta, DeltaTracker};
pub use eisenstein::EisensteinRegister;
pub use gossip::{exchange as gossip_exchange, GossipMessage, GossipNode};
pub use merge::Merge;
pub use merkle::StateHash;
pub use orset::ConstraintORSet;
#[cfg(feature = "plato")]
pub use plato::PlatoClient;
pub use pncounter::PNCounter;
pub use simulation::Simulation;
pub use state::ConstraintState;
pub use tile::FleetTile;
pub use vclock::VectorClock;
