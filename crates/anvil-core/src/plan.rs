use std::collections::{HashMap, HashSet, VecDeque};
use indexmap::IndexMap;
use anvil_tools::{tools::Tool, port::{Cardinality, Direction}};

#[derive(Debug, Clone)]
pub struct Plan<'a> {
    pub nodes: IndexMap<ToolKey<'a>, Tool<'a>>,
    pub edges: HashMap<ToolKey<'a>, Vec<(ToolKey<'a>, Edge<'a>)>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ToolKey<'a> {
    pub scope: &'a str,
    pub id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PortKey<'a> {
    pub tool: ToolKey<'a>,
    pub port: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PortConfig<'a> {
    pub tool: ToolKey<'a>,
    pub port: Option<&'a str>,   // None = default
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Edge<'a> {
    pub src: PortKey<'a>,
    pub dst: PortKey<'a>,
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub name: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("unknown tool id {0}")]
    UnknownTool(u32),

    #[error("port '{port}' not found on tool {tool_id}")]
    UnknownPort { tool_id: u32, port: String },

    #[error("port '{port}' on tool {tool_id} has invalid direction")]
    InvalidPortDirection { tool_id: u32, port: String },

    #[error("missing required port '{port}' on tool {tool_id}")]
    MissingRequiredPort { tool_id: u32, port: String },

    #[error("port '{port}' on tool {tool_id} allows only one connection")]
    CardinalityViolation { tool_id: u32, port: String },

    #[error("execution plan contains a cycle")]
    CycleDetected,

    #[error("duplicate tool id {tool_id} encountered")]
    DuplicateToolId { tool_id: u32 },

    #[error("invalid port reference {0}")]
    InvalidPortReference(String),

    #[error("invalid tool id {0}")]
    InvalidToolId(String),

    #[error("invalid port id {port_id} for tool {tool_id}")]
    InvalidPortId { tool_id: u32, port_id: String },
}

impl<'a> Plan<'a> {
    pub fn build(name: &'a str, tools: &'a [Tool]) -> Result<Self, PlanError>
    {
        let mut nodes: IndexMap<ToolKey<'a>, Tool> = IndexMap::new();
        let mut enabled = HashSet::new();
        let mut tool_keys = HashSet::new();
        let mut raw_edges = Vec::new();

        let scope = name;

        for tool in tools {
            let tool_key = ToolKey { scope, id: tool.id() };
            if tool_keys.insert(tool_key.clone()) {
                if tool.enabled() {
                    enabled.insert(tool_key);
                    raw_edges.append(&mut extract_connections(scope, tool)?);

                    nodes.insert(ToolKey { scope, id: tool.id() }, tool.clone());
                }
            } else {
                return Err(PlanError::DuplicateToolId { tool_id: tool.id() });
            }
        }
        raw_edges.retain(|c| enabled.contains(&c.dst_port.tool));

        let mut edges: HashMap<ToolKey, Vec<(ToolKey, Edge)>> = HashMap::new();
        let mut connections = HashMap::new();

        for edge in raw_edges {
            let src_key = ToolKey { scope, id: edge.src_id };
            let dst_key = edge.dst_port.tool;

            let src = nodes.get(&src_key).ok_or(PlanError::UnknownTool(src_key.id))?;
            let dst = nodes.get(&dst_key).ok_or(PlanError::UnknownTool(dst_key.id))?;

            let src_port = src
                .ports()
                .iter()
                .find(|p| p.name == edge.src_port)
                .ok_or(PlanError::UnknownPort {
                    tool_id: src_key.id,
                    port: edge.src_port.to_string(),
                })?;
            if src_port.direction != Direction::Output {
                return Err(PlanError::InvalidPortDirection {
                    tool_id: src_key.id,
                    port: edge.src_port.to_string(),
                });
            }

            let dst_port_name = match edge.dst_port.port {
                Some(p) => p,
                None => dst
                    .default_input_port()
                    .ok_or(PlanError::MissingRequiredPort {
                        tool_id: dst_key.id,
                        port: "input".to_string(),
                    })?
            };
            let dst_port = dst
                .ports()
                .iter()
                .find(|p| p.name == dst_port_name)
                .ok_or(PlanError::UnknownPort {
                    tool_id: dst_key.id,
                    port: dst_port_name.to_string(),
                })?;
            if dst_port.direction != Direction::Input {
                return Err(PlanError::InvalidPortDirection {
                    tool_id: dst_key.id,
                    port: dst_port_name.to_string(),
                });
            }

            let src_ports = src.ports();
            if !src_ports.contains(src_port) {
                return Err(PlanError::UnknownPort {
                    tool_id: src_key.id,
                    port: src_port.name.to_string(),
                });
            }

            let dst_ports = dst.ports();
            if !dst_ports.contains(dst_port) {
                return Err(PlanError::UnknownPort {
                    tool_id: dst_key.id,
                    port: dst_port.name.to_string(),
                });
            }

            let entry = connections.entry((dst_key.clone(), dst_port.name)).or_insert(0);
            *entry += 1;
            if dst_port.cardinality == Cardinality::Single && *entry > 1 {
                return Err(PlanError::CardinalityViolation {
                    tool_id: dst_key.id,
                    port: dst_port.name.to_string(),
                });
            }

            edges
                .entry(src_key.clone())
                .or_default()
                .push((dst_key.clone(), Edge { 
                    src: PortKey { tool: src_key, port: src_port.name },
                    dst: PortKey { tool: dst_key, port: dst_port.name },
                }));
        }

        for (key, tool) in nodes.iter() {
            for port in tool.ports().iter().filter(|p| p.required && p.direction == Direction::Input) {
                let connected = connections
                    .get(&(key.clone(), port.name))
                    .copied()
                    .unwrap_or(0);

                if connected == 0 {
                    return Err(PlanError::MissingRequiredPort {
                        tool_id: key.id,
                        port: port.name.to_string(),
                    });
                }
            }
        }

        let plan = Self { nodes, edges };
        validate_dag(&plan)?;

        Ok(plan.clone())
    }
}

fn validate_dag(plan: &Plan) -> Result<(), PlanError>
{
    let mut in_degree = HashMap::<ToolKey, usize>::new();

    for key in plan.nodes.keys() {
        in_degree.insert(key.clone(), 0);
    }

    for targets in plan.edges.values() {
        for (dst, _) in targets {
            *in_degree.get_mut(dst).unwrap() += 1;
        }
    }

    let mut queue = VecDeque::new();
    for (key, deg) in in_degree.iter() {
        if *deg == 0 {
            queue.push_back(key.clone());
        }
    }

    let mut visited = 0;
    while let Some(node) = queue.pop_front() {
        visited += 1;
        if let Some(children) = plan.edges.get(&node) {
            for (child, _) in children {
                let d = in_degree.get_mut(child).unwrap();
                *d -= 1;
                if *d == 0 {
                    queue.push_back(child.clone());
                }
            }
        }
    }

    if visited != plan.nodes.len() {
        return Err(PlanError::CycleDetected);
    }

    Ok(())
}

pub type Connections<'a> = Vec<Connection<'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Connection<'a> {
    pub src_id: u32,
    pub src_port: &'a str,
    pub dst_port: PortConfig<'a>,
}

fn extract_connections<'a>(
    scope: &'a str,
    tool: &'a Tool
) -> Result<Connections<'a>, PlanError>
{
    let src_id = tool.id();

    let mut connections = vec![];
    for output in tool.outputs() {
        let src_port = output.name;
        let dst_port = parse_port_ref(output.port, scope)?;

        connections.push(Connection { src_id, src_port, dst_port });
    }

    Ok(connections)
}

fn parse_port_ref<'a>(
    raw: &'a str,
    scope: &'a str,
) -> Result<PortConfig<'a>, PlanError>
{
    use PlanError::{InvalidPortReference, InvalidToolId};

    let parts: Vec<&str> = raw.split(':').collect();
    match parts.len() {
        1 => {
            // <tool-id>
            let tool_id = parts[0].parse::<u32>().or(Err(InvalidToolId(parts[0].to_string())))?;
            Ok(PortConfig {
                tool: ToolKey { scope, id: tool_id },
                port: None,
            })
        },
        2 => {
            if let Ok(tool_id) = parts[0].parse::<u32>() {
                // <tool-id>:<port>
                Ok(PortConfig {
                    tool: ToolKey { scope, id: tool_id },
                    port: Some(parts[1]),
                })
            } else {
                // <scope>:<tool-id>
                let tool_id = parts[1].parse::<u32>().or(Err(InvalidToolId(parts[1].to_string())))?;
                Ok(PortConfig {
                    tool: ToolKey { scope: parts[0], id: tool_id },
                    port: None,
                })
            }
        },
        3 => {
            // <scope>::<toold-id>:<port>
            let tool_id = parts[1].parse::<u32>().or(Err(InvalidToolId(parts[1].to_string())))?;
            Ok(PortConfig {
                tool: ToolKey { scope: parts[0], id: tool_id },
                port: Some(parts[2]),
            })
        },
        _ => Err(InvalidPortReference(raw.to_string())),
    }
}
