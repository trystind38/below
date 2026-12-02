/*  astar.rs contains the general implementation of the A* search algorithm.
 *
 *  It allows for solving for a path between 2 points, given the graph those 2 points are on.
 *
 *  To adapt to a platformer, that work is done outside of this general implementation.
 *  It doesn't need to know how neighbors and traversal costs are calculated, it just needs to be provided the 2 points and graph.
 */

use bevy::prelude::*;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub position: IVec2,
    pub g_cost: i32,
    pub f_score: i32,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f_score.cmp(&self.f_score)
        .then_with(|| other.g_cost.cmp(&self.g_cost))
        .then_with(|| other.position.y.cmp(&self.position.y))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TraversalType {
    Walk,
    Fall,
    Jump,
}

#[derive(Debug, Clone, Copy)]
pub struct Neighbor {
    pub position: IVec2,
    pub traversal_cost: i32,
    pub traversal_type: TraversalType,
}

// The NodeGraph contains every Node, represented by their IVec2, paired with their list of neighbors
#[derive(Resource, Default)]
pub struct NodeGraph {
    pub neighbors: HashMap<IVec2, Vec<Neighbor>>
}

pub type Path = Vec<IVec2>;

pub fn euclidean_distance(from: IVec2, to: IVec2) -> i32 {
    ((from.x - to.x).pow(2) + (from.y - to.y).pow(2)).isqrt()
}

pub fn manhattan_distance(from: IVec2, to: IVec2) -> i32 {
    (from.x - to.x).abs() + (from.y - to.y).abs()
}

pub fn astar_path(
    start: IVec2,
    destination: IVec2,
    graph: &NodeGraph
) -> Option<Path> {
    let mut open = BinaryHeap::new();
    let mut parents: HashMap<IVec2, IVec2> = HashMap::new();
    let mut g_costs: HashMap<IVec2, i32> = HashMap::new();

    // Start by inserting the current start position into the g_costs HashMap "log" with a cost of 0.
    g_costs.insert(start, 0);

    // The open BinaryHeap tracks what nodes are being explored for the path.
    open.push(Node {
        position: start,
        g_cost: 0,
        f_score: manhattan_distance(start, destination),
    });

    // While there are "nodes" in that open BinaryHeap,
    while let Some(current_node) = open.pop() {
        let position = current_node.position;

        // If the current node's g cost this time around is the greatest, we skip searching this node
        if current_node.g_cost > g_costs[&position] {
            continue;
        }

        // If we're at the destination,
        if position == destination {
            let mut path: Path = vec![position];
            let mut current_position = position;

            // construct the path that led us here and return it
            while let Some(&parent) = parents.get(&current_position) {
                path.push(parent);
                current_position = parent;
            }
            path.reverse();
            return Some(path);
        }

        // If not at the destination and the base cases were false:

        // check current position's neighboring positions
        if let Some(neighbors) = graph.neighbors.get(&position) {
            // For every neighbor,
            for &current_neighbor in neighbors { // TraversalType doesn't matter
                let new_g_cost = current_node.g_cost + current_neighbor.traversal_cost;
                let current_g_cost = g_costs.get(&current_neighbor.position).copied().unwrap_or(i32::MAX);

                // The neighbor is the way to go if the new g cost to it is less
                if new_g_cost < current_g_cost {
                    parents.insert(current_neighbor.position, current_node.position);
                    g_costs.insert(current_neighbor.position, new_g_cost);
                    open.push(Node {
                        position: current_neighbor.position,
                        g_cost: new_g_cost,
                        f_score: new_g_cost + manhattan_distance(current_neighbor.position, destination),
                    });
                }
            }
        }
    }

    None
}
