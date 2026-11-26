use std::cmp::max;
use std::collections::HashSet;
use std::rc::Rc;

pub fn part_1(input: Vec<Blueprint>) -> u64 {
    input
        .iter()
        .enumerate()
        .map(|(input, blueprint)| {
            (input + 1) as u64 * solve_internal(blueprint, 24, false).best_value as u64
        })
        .sum()
}

pub fn part_2(input: Vec<Blueprint>) -> u64 {
    input
        .iter()
        .take(3)
        .map(|blueprint| solve_internal(blueprint, 32, false).best_value as u64)
        .product()
}

fn parse_input(input: &str) -> Vec<Blueprint> {
    input
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let values: Vec<u8> = line.split(' ').flat_map(str::parse::<u8>).collect();
            [
                [values[0], 0, 0, 0],
                [values[1], 0, 0, 0],
                [values[2], values[3], 0, 0],
                [values[4], 0, values[5], 0],
            ]
        })
        .collect()
}

pub fn solve_internal(input: &Blueprint, step_count: u8, collect_stats: bool) -> SolutionSpace {
    let mut states = SolutionSpace::new(*input, collect_stats);
    states.solve(step_count);
    if collect_stats {
        println!("States visited: {}", states.total_states);
        for state in states.final_states.iter() {
            println!("State: {:?}, {:?}", state.0, state.1)
        }
    }
    states
}

pub struct SolutionSpace {
    states: Vec<State>,
    blueprint: Rc<Blueprint>,

    //statistics
    prediction_values: [u16; 32],
    best_value: u16,
    total_states: usize,
    final_states: HashSet<(Robots, Products)>,
    collect_stats: bool,
}

impl SolutionSpace {
    fn new(blueprint: Blueprint, collect_stats: bool) -> SolutionSpace {
        SolutionSpace {
            states: Vec::new(),
            blueprint: Rc::new(blueprint),
            prediction_values: [0; 32],
            best_value: 0,
            total_states: 1,
            final_states: HashSet::new(),
            collect_stats,
        }
    }

    fn contains(&self, collectors: Robots, products: Products) -> bool {
        self.final_states.contains(&(collectors, products))
    }

    fn solve(&mut self, last_round: u8) {
        self.states
            .push(State::new([1, 0, 0, 0], last_round, &self.blueprint));

        while let Some(current_state) = self.states.pop() {
            if current_state.get_value() > 0 {
                let state_prediction = current_state.value_prediction();
                if self.prediction_values[(last_round - current_state.steps_remaining) as usize]
                    < state_prediction
                {
                    self.prediction_values[(last_round - current_state.steps_remaining) as usize] =
                        state_prediction;
                } else if (state_prediction as f32)
                    < self.prediction_values[(last_round - current_state.steps_remaining) as usize]
                        as f32
                        * 0.7
                {
                    continue;
                }
            }
            for new_state in self.generate_from_state(&current_state) {
                self.total_states += 1;

                if new_state.steps_remaining == 0 {
                    self.best_value = max(self.best_value, new_state.get_value());
                    if self.collect_stats {
                        self.final_states
                            .insert((new_state.collectors, new_state.inventory));
                    }
                } else {
                    self.states.push(new_state);
                }
            }
        }
    }

    fn generate_from_state(&self, state: &State) -> Vec<State> {
        ACTION_SET
            .iter()
            .filter(|action| state.is_action_valid(action))
            .map(|action| {
                let mut new_state = state.clone();
                new_state.execute_action(action);
                new_state
            })
            .collect()
    }
}

#[derive(Clone, PartialEq, Eq)]
struct State {
    steps_remaining: u8,
    collectors: Robots,
    inventory: Products,
    blueprint: Rc<Blueprint>,
}

impl State {
    fn new(robot_inventory: Robots, steps_remaining: u8, blueprint: &Rc<Blueprint>) -> State {
        State {
            steps_remaining,
            collectors: robot_inventory,
            inventory: [0, 0, 0, 0],
            blueprint: Rc::clone(blueprint),
        }
    }

    fn construct_new_collector(&mut self, robot: Resource) {
        for resource in RESOURCE_SET {
            self.inventory[resource as usize] -=
                self.blueprint[robot as usize][resource as usize] as u16;
        }
        self.collectors[robot as usize] += 1;
    }

    fn collect_resources(&mut self, steps: u8) {
        for resource in RESOURCE_SET {
            self.inventory[resource as usize] += (steps * self.collectors[resource as usize]) as u16
        }
        self.steps_remaining -= steps;
    }

    fn steps_until_collector_constructed(&self, resource: Resource) -> u8 {
        RESOURCE_SET
            .iter()
            .map(|res| {
                (
                    self.blueprint[resource as usize][*res as usize] as u16,
                    self.inventory[*res as usize],
                    self.collectors[*res as usize] as u16,
                )
            })
            .filter(|(cost, owned, _)| cost > owned)
            .map(|(cost, owned, factor)| (1 + (cost - owned).div_ceil(factor)) as u8) //we will buy in first round after we have enough resources
            .max()
            .unwrap_or(1) // if we already have enough resources, we can buy next turn.
    }

    fn collector_construction_rate(&self, resource: Resource) -> f32 {
        RESOURCE_SET
            .iter()
            .map(|res| {
                (
                    self.blueprint[resource as usize][*res as usize],
                    self.collectors[*res as usize],
                )
            })
            .map(|(cost, factor)| cost as f32 / factor as f32) //we will buy in first round after we have enough resources
            .reduce(f32::max)
            .unwrap_or(1.0)
    }

    fn is_demand_saturated(&self, resource: Resource) -> bool {
        self.collectors[resource as usize]
            == match resource {
                Resource::Geode => u8::MAX,
                Resource::Ore => self
                    .blueprint
                    .iter()
                    .skip(1)
                    .map(|products| products[Resource::Ore as usize])
                    .max()
                    .unwrap_or(0),
                _ => self.blueprint[resource as usize + 1][resource as usize],
            }
    }

    fn are_collectors_purchasable(&self, resource: Resource) -> bool {
        match resource {
            Resource::Ore => true,
            Resource::Clay => true,
            Resource::Obsidian => self.collectors[Resource::Clay as usize] > 0,
            Resource::Geode => self.collectors[Resource::Obsidian as usize] > 0,
        }
    }

    fn is_action_valid(&self, action: &Action) -> bool {
        match *action {
            Action::Finish => {
                self.collectors[Resource::Geode as usize] > 0
                    && self.steps_until_collector_constructed(Resource::Geode)
                        >= self.steps_remaining
            }
            Action::Buy(res) => {
                self.are_collectors_purchasable(res)
                    && !self.is_demand_saturated(res)
                    && self.steps_until_collector_constructed(res) <= self.steps_remaining
            }
        }
    }

    fn value_prediction(&self) -> u16 {
        // derived from arithmetic series sum S_n = ((a_1 + a_n) / 2) * n
        let resource = Resource::Geode;
        self.inventory[resource as usize] // baseline value
          + (self.collectors[resource as usize] as f32 //starting growth rate
            + (self.collectors[resource as usize] as f32  *
               (self.steps_remaining as f32 / self.collector_construction_rate(resource))) //maximum achievable growth rate
                  / f32::ceil(self.collector_construction_rate(resource)) // discrete growth rate increase
            ) as u16 * self.steps_remaining as u16
    }

    fn execute_action(&mut self, action: &Action) {
        match action {
            Action::Buy(res) => {
                let steps = self.steps_until_collector_constructed(*res);
                self.collect_resources(steps);
                self.construct_new_collector(*res)
            }
            Action::Finish => {
                self.collect_resources(self.steps_remaining);
            }
        }
    }

    fn get_value(&self) -> u16 {
        self.inventory[Resource::Geode as usize]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Resource {
    Ore,
    Clay,
    Obsidian,
    Geode,
}

static RESOURCE_SET: [Resource; 4] = [
    Resource::Ore,
    Resource::Clay,
    Resource::Obsidian,
    Resource::Geode,
];

type Products = [u16; 4];
type Robots = [u8; 4];
type Blueprint = [[u8; 4]; 4];

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Buy(Resource),
    Finish,
}

static ACTION_SET: [Action; 5] = [
    Action::Buy(Resource::Ore),
    Action::Buy(Resource::Clay),
    Action::Buy(Resource::Obsidian),
    Action::Buy(Resource::Geode),
    Action::Finish,
];

#[cfg(test)]
mod test {
    use crate::day19::{Blueprint, parse_input, part_1, part_2, solve_internal};

    static EXAMPLE_BLUEPRINT: Blueprint = [[4, 0, 0, 0], [2, 0, 0, 0], [3, 14, 0, 0], [2, 0, 7, 0]];
    static SECOND_BLUEPRINT: Blueprint = [[2, 0, 0, 0], [3, 0, 0, 0], [3, 8, 0, 0], [3, 0, 12, 0]];

    #[test]
    fn part_1_example() {
        assert_eq!(
            33,
            part_1(vec![EXAMPLE_BLUEPRINT.clone(), SECOND_BLUEPRINT.clone()])
        );
    }

    #[test]
    fn part_1_answer() {
        assert_eq!(1528, part_1(parse_input(include_str!("input.txt"))));
    }

    #[test]
    fn part_2_answer() {
        assert_eq!(16926, part_2(parse_input(include_str!("input.txt"))));
    }

    #[test]
    fn part_1_example_correctness_1() {
        assert_eq!(9, solve_internal(&EXAMPLE_BLUEPRINT, 24, false).best_value);
    }

    #[test]
    fn part_1_example_2() {
        assert_eq!(12, solve_internal(&SECOND_BLUEPRINT, 24, false).best_value);
    }

    #[test]
    fn part_2_example_correctness_1() {
        assert_eq!(56, solve_internal(&EXAMPLE_BLUEPRINT, 32, false).best_value);
    }

    #[test]
    fn part_2_example_correctness_2() {
        assert_eq!(62, solve_internal(&SECOND_BLUEPRINT, 32, false).best_value);
    }

    #[test]
    fn part_1_example_correctness_3() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 3, true).contains([1, 1, 0, 0], [1, 0, 0, 0]));
    }

    #[test]
    fn part_1_example_correctness_5() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 5, true).contains([1, 2, 0, 0], [1, 2, 0, 0]));
    }

    #[test]
    fn part_1_example_correctness_7() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 7, true).contains([1, 3, 0, 0], [1, 6, 0, 0]));
    }

    #[test]
    fn part_1_example_correctness_11() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 11, true).contains([1, 3, 1, 0], [2, 4, 0, 0]));
    }

    #[test]
    fn part_1_example_correctness_12() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 12, true).contains([1, 4, 1, 0], [1, 7, 1, 0]));
    }

    #[test]
    fn part_1_example_correctness_15() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 15, true).contains([1, 4, 2, 0], [1, 5, 4, 0]));
    }

    #[test]
    fn part_1_example_correctness_18() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 18, true).contains([1, 4, 2, 1], [2, 17, 3, 0]));
    }

    #[test]
    fn part_1_example_correctness_21() {
        assert!(solve_internal(&EXAMPLE_BLUEPRINT, 21, true).contains([1, 4, 2, 2], [3, 29, 2, 3]));
    }
}
