use super::node::NodeId;
use super::*;

impl DirectBackend {
    // Benchmarks show that `tick_node` getting inlined into `tick` causes worse perf.
    #[inline(never)]
    pub fn tick_node(&mut self, node_id: NodeId) {
        let node = &mut self.nodes[node_id];
        node.pending_tick = false;

        match node.ty {
            NodeType::Repeater {
                delay,
                facing_diode,
            } => {
                if node.locked {
                    return;
                }

                let should_be_powered = get_bool_input(node);
                if node.powered && !should_be_powered {
                    self.set_node(node_id, false, 0);
                } else if !node.powered {
                    if !should_be_powered {
                        let priority = if self.chungus_compat && facing_diode {
                            TickPriority::Highest
                        } else {
                            TickPriority::Higher
                        };
                        schedule_tick(&mut self.scheduler, node_id, node, delay as usize, priority);
                    }
                    self.set_node(node_id, true, 15);
                }
            }
            NodeType::Torch => {
                let should_be_powered = !get_bool_input(node);
                if node.powered != should_be_powered {
                    self.set_node(node_id, should_be_powered, bool_to_ss(should_be_powered));
                }
            }
            NodeType::Comparator {
                mode, far_input, ..
            } => {
                let (mut input_power, side_input_power) = get_all_input(node);
                if let Some(far_override) = far_input
                    && input_power < 15
                {
                    input_power = far_override.get();
                }
                let old_strength = node.output_power;
                let new_strength = calculate_comparator_output(mode, input_power, side_input_power);
                if new_strength != old_strength {
                    self.set_node(node_id, new_strength > 0, new_strength);
                }
            }
            NodeType::Lamp => {
                let should_be_lit = get_bool_input(node);
                if node.powered && !should_be_lit {
                    self.set_node(node_id, false, 0);
                }
            }
            NodeType::Button => {
                if node.powered {
                    self.set_node(node_id, false, 0);
                }
            }
            _ => {} //unreachable!("Node {:?} should not be ticked!", node.ty),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::node::{ForwardLinkRange, Node, NodeInput, NodeType, Nodes};
    use super::*;

    fn backend(chungus: bool) -> DirectBackend {
        let mut input = NodeInput::default();
        input.ss_counts[0] = 255;
        DirectBackend {
            nodes: Nodes::new(Box::new([Node {
                ty: NodeType::Repeater {
                    delay: 1,
                    facing_diode: true,
                },
                default_inputs: input.clone(),
                side_inputs: input,
                fwd_link_range: ForwardLinkRange::default(),
                is_io: false,
                powered: false,
                locked: false,
                output_power: 0,
                changed: false,
                pending_tick: true,
            }])),
            chungus_compat: chungus,
            ..Default::default()
        }
    }

    #[test]
    fn chungus_repeater_uses_old_priority() {
        let mut backend = backend(true);
        let node = backend.nodes.get(0);

        backend.tick_node(node);

        let queues = &backend.scheduler.queues_deque[1].0;
        assert_eq!(queues[TickPriority::Highest as usize], vec![node]);
        assert!(queues[TickPriority::Higher as usize].is_empty());
    }

    #[test]
    fn normal_repeater_uses_current_priority() {
        let mut backend = backend(false);
        let node = backend.nodes.get(0);

        backend.tick_node(node);

        let queues = &backend.scheduler.queues_deque[1].0;
        assert_eq!(queues[TickPriority::Higher as usize], vec![node]);
        assert!(queues[TickPriority::Highest as usize].is_empty());
    }
}
