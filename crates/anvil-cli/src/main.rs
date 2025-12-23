use anvil_core::{plan::Plan, workflow::Workflow};
use clap::Parser;
use std::fs;

#[derive(Parser)]
struct Args {
    #[arg(short, long)]
    workflow: String,
}

fn main() -> anyhow::Result<()>
{
    let args = Args::parse();

    let yaml = fs::read_to_string(&args.workflow)?;
    let workflow: Workflow = serde_yaml::from_str(&yaml)?;

    println!("Loaded workflow: {}", workflow.name);

    let plan = Plan::build(workflow.name, &workflow.tools)?;

    println!("Execution plan validated successfully");
    println!("Tools:");
    for (key, tool) in plan.nodes.iter() {
        println!("  {}: {}", key.id, tool.name());
    }

    println!("Edges:");
    for (src, dsts) in plan.edges.iter() {
        for (dst, edge) in dsts {
            println!(
                "  {}:{} -> {}:{}",
                src.id, edge.src.port, dst.id, edge.dst.port
            );
        }
    }

    Ok(())
}
