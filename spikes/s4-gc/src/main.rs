//! Spike S4 — collector shape.
//!
//! Question: is a non-moving mark-sweep collector good enough for the first
//! runtime, or does the moving alternative pay for itself?
//!
//! Two collectors are built over the same object graph and driven by the same
//! workload:
//!
//! * `marksweep` — non-moving. Allocation from a free list of reclaimed slots,
//!   mark from the roots, sweep the unmarked into the free list. Objects never
//!   move, so a handle or a raw pointer stays valid across a collection; the
//!   price is fragmentation and a sweep proportional to the heap.
//! * `compact` — moving. Bump allocation into the active semispace, and on
//!   collection the survivors are copied, in order, into the other semispace.
//!   The price is the copy and the pointer fix-up; the gain is that allocation
//!   is a pointer bump and the heap stays dense.
//!
//! Workload: a forest of binary trees. Half the trees are dropped before each
//! collection, so exactly 50% of the objects are garbage and the collector has
//! real work to do.
//!
//! Objects are addressed by index, never by pointer, so the measurement is of
//! the collector and not of `unsafe` pointer chasing.
//!
//! Run: `./run.sh` (writes spikes/results/s4.txt).

use std::time::Instant;

const NIL: u32 = u32::MAX;
const NODE_BYTES: usize = 32;
const TREES: usize = 128;
const NODES_PER_TREE: usize = 1_000;
const ROUNDS: usize = 8;

#[derive(Clone, Copy, Default)]
struct Node {
    left: u32,
    right: u32,
    payload: u64,
}

/// Builds the forest: tree `t` occupies indices `t * NODES_PER_TREE ..`.
/// Node `i` of a tree has children `2i+1` and `2i+2` inside the same tree.
fn build_nodes() -> Vec<Node> {
    let mut nodes = Vec::with_capacity(TREES * NODES_PER_TREE);
    for tree in 0..TREES {
        let base = tree * NODES_PER_TREE;
        for i in 0..NODES_PER_TREE {
            let left = 2 * i + 1;
            let right = 2 * i + 2;
            nodes.push(Node {
                left: if left < NODES_PER_TREE {
                    (base + left) as u32
                } else {
                    NIL
                },
                right: if right < NODES_PER_TREE {
                    (base + right) as u32
                } else {
                    NIL
                },
                payload: i as u64,
            });
        }
    }
    nodes
}

// ------------------------------------------------------------ mark-sweep ----

struct MarkSweep {
    slots: Vec<Node>,
    allocated: Vec<bool>,
    marked: Vec<bool>,
    free: Vec<u32>,
    mark_stack: Vec<u32>,
}

impl MarkSweep {
    fn new() -> Self {
        Self {
            slots: Vec::new(),
            allocated: Vec::new(),
            marked: Vec::new(),
            free: Vec::new(),
            mark_stack: Vec::new(),
        }
    }

    fn alloc(&mut self, node: Node) -> u32 {
        if let Some(index) = self.free.pop() {
            self.slots[index as usize] = node;
            self.allocated[index as usize] = true;
            self.marked[index as usize] = false;
            index
        } else {
            self.slots.push(node);
            self.allocated.push(true);
            self.marked.push(false);
            (self.slots.len() - 1) as u32
        }
    }

    fn collect(&mut self, roots: &[u32]) -> usize {
        self.mark_stack.clear();
        for root in roots {
            self.mark_stack.push(*root);
        }
        while let Some(index) = self.mark_stack.pop() {
            if !self.allocated[index as usize] || self.marked[index as usize] {
                continue;
            }
            self.marked[index as usize] = true;
            let node = self.slots[index as usize];
            if node.left != NIL {
                self.mark_stack.push(node.left);
            }
            if node.right != NIL {
                self.mark_stack.push(node.right);
            }
        }

        let mut live = 0;
        for index in 0..self.slots.len() {
            if !self.allocated[index] {
                continue;
            }
            if self.marked[index] {
                self.marked[index] = false;
                live += 1;
            } else {
                self.allocated[index] = false;
                self.free.push(index as u32);
            }
        }
        live
    }

    fn set(&mut self, index: u32, node: Node) {
        self.slots[index as usize] = node;
    }

    fn capacity_bytes(&self) -> usize {
        self.slots.len() * NODE_BYTES
    }
}

// -------------------------------------------------------------- compact ----

struct Compact {
    from: Vec<Node>,
    to: Vec<Node>,
    marked: Vec<bool>,
    forward: Vec<u32>,
    mark_stack: Vec<u32>,
}

impl Compact {
    fn new() -> Self {
        Self {
            from: Vec::new(),
            to: Vec::new(),
            marked: Vec::new(),
            forward: Vec::new(),
            mark_stack: Vec::new(),
        }
    }

    fn alloc(&mut self, node: Node) -> u32 {
        self.from.push(node);
        (self.from.len() - 1) as u32
    }

    fn collect(&mut self, roots: &mut [u32]) -> usize {
        self.marked.clear();
        self.marked.resize(self.from.len(), false);
        self.mark_stack.clear();
        for root in roots.iter() {
            self.mark_stack.push(*root);
        }
        while let Some(index) = self.mark_stack.pop() {
            if self.marked[index as usize] {
                continue;
            }
            self.marked[index as usize] = true;
            let node = self.from[index as usize];
            if node.left != NIL {
                self.mark_stack.push(node.left);
            }
            if node.right != NIL {
                self.mark_stack.push(node.right);
            }
        }

        // Copy survivors in address order, recording where each one landed.
        self.forward.clear();
        self.forward.resize(self.from.len(), NIL);
        self.to.clear();
        for (index, node) in self.from.iter().enumerate() {
            if self.marked[index] {
                self.forward[index] = self.to.len() as u32;
                self.to.push(*node);
            }
        }

        // Fix the links of the copies, then the roots.
        for node in &mut self.to {
            if node.left != NIL {
                node.left = self.forward[node.left as usize];
            }
            if node.right != NIL {
                node.right = self.forward[node.right as usize];
            }
        }
        for root in roots.iter_mut() {
            *root = self.forward[*root as usize];
        }

        let live = self.to.len();
        std::mem::swap(&mut self.from, &mut self.to);
        live
    }

    fn set(&mut self, index: u32, node: Node) {
        self.from[index as usize] = node;
    }

    fn capacity_bytes(&self) -> usize {
        // Used slots, not Vec capacity: the prototype's geometric growth is an
        // artefact of `Vec`, not a property of the collector.
        (self.from.len() + self.to.len()) * NODE_BYTES
    }
}

// -------------------------------------------------------------- harness ----

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    samples[samples.len() / 2]
}

/// Allocates the whole forest and links it, returning the roots of the trees
/// selected by `live`.
///
/// Links are written from the indices the collector actually returned, because a
/// free-list allocator does not hand out contiguous slots. Assuming contiguity
/// would silently benchmark a broken graph.
fn build_forest<A>(
    arena: &mut A,
    alloc: impl Fn(&mut A, Node) -> u32,
    set: impl Fn(&mut A, u32, Node),
    live: impl Fn(usize) -> bool,
) -> Vec<u32> {
    let total = TREES * NODES_PER_TREE;
    let mut indices = Vec::with_capacity(total);
    for _ in 0..total {
        indices.push(alloc(arena, Node::default()));
    }

    for tree in 0..TREES {
        let base = tree * NODES_PER_TREE;
        for i in 0..NODES_PER_TREE {
            let left = if 2 * i + 1 < NODES_PER_TREE {
                indices[base + 2 * i + 1]
            } else {
                NIL
            };
            let right = if 2 * i + 2 < NODES_PER_TREE {
                indices[base + 2 * i + 2]
            } else {
                NIL
            };
            set(
                arena,
                indices[base + i],
                Node {
                    left,
                    right,
                    payload: i as u64,
                },
            );
        }
    }

    (0..TREES)
        .filter(|tree| live(*tree))
        .map(|tree| indices[tree * NODES_PER_TREE])
        .collect()
}

fn main() {
    println!("S4 workload trees={TREES} nodes_per_tree={NODES_PER_TREE} rounds={ROUNDS}");
    println!("S4 node_bytes={NODE_BYTES} garbage_fraction=0.5");

    // --- mark-sweep ---
    let mut sweep = MarkSweep::new();
    let mut alloc_seconds = 0.0f64;
    let mut pauses = Vec::new();
    let mut allocated = 0usize;

    for round in 0..ROUNDS {
        let start = Instant::now();
        let roots = build_forest(
            &mut sweep,
            MarkSweep::alloc,
            MarkSweep::set,
            |tree| (tree + round) % 2 != 0,
        );
        alloc_seconds += start.elapsed().as_secs_f64();
        allocated += TREES * NODES_PER_TREE;

        let start = Instant::now();
        let live = sweep.collect(&roots);
        let pause = start.elapsed().as_secs_f64() * 1e6;
        pauses.push(pause);
        println!(
            "S4 marksweep round={round} live={live} capacity_slots={} pause_us={pause:.1}",
            sweep.slots.len()
        );
    }

    println!(
        "S4 marksweep alloc_ns_per_obj={:.1} pause_median_us={:.1} pause_max_us={:.1} capacity_bytes={}",
        alloc_seconds / allocated as f64 * 1e9,
        median(pauses.clone()),
        pauses.iter().copied().fold(0.0f64, f64::max),
        sweep.capacity_bytes()
    );

    // --- compact ---
    let mut compact = Compact::new();
    let mut alloc_seconds = 0.0f64;
    let mut pauses = Vec::new();
    let mut allocated = 0usize;

    for round in 0..ROUNDS {
        let start = Instant::now();
        let mut roots = build_forest(
            &mut compact,
            Compact::alloc,
            Compact::set,
            |tree| (tree + round) % 2 != 0,
        );
        alloc_seconds += start.elapsed().as_secs_f64();
        allocated += TREES * NODES_PER_TREE;

        let start = Instant::now();
        let live = compact.collect(&mut roots);
        let pause = start.elapsed().as_secs_f64() * 1e6;
        pauses.push(pause);
        println!(
            "S4 compact round={round} live={live} capacity_slots={} pause_us={pause:.1}",
            compact.from.len()
        );
    }

    println!(
        "S4 compact alloc_ns_per_obj={:.1} pause_median_us={:.1} pause_max_us={:.1} capacity_bytes={}",
        alloc_seconds / allocated as f64 * 1e9,
        median(pauses.clone()),
        pauses.iter().copied().fold(0.0f64, f64::max),
        compact.capacity_bytes()
    );
}
