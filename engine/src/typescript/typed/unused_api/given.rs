//! Where the elements end up that functions and methods give back to other files.
use super::Analysis;
use super::methods::Methods;
use super::origins::Origins;
use super::placement::{Placement, Spot, Start, placements_from};
use super::references::walked;
use super::sites::{Given, Site, tags_around};
use super::uses::Uses;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Follows the elements that class methods give back to the places where other code calls the methods.
pub fn settle_given(analysis: &mut Analysis) -> Result<(), String> {
    let given = std::mem::take(&mut analysis.registry.outside.elements.given);
    let methods: HashSet<(String, u32)> = given.iter().map(|given| given.method.clone()).collect();
    let places = Methods::of_project(analysis, methods)?;
    for Given { target, method, fixed } in given {
        let calls = places.of(&method).iter();
        let sites = calls.map(|call| Site::new(&call.path, call.around.clone(), &call.spot, &fixed));
        let sites: Vec<Site> = sites.collect();
        analysis
            .registry
            .outside
            .elements
            .sites
            .entry(target)
            .or_default()
            .extend(sites);
    }
    Ok(())
}

/// Follows the markers that exported functions give back to the places where other files call the functions.
pub fn settle_exported(analysis: &mut Analysis, origins: &mut Origins) -> Result<(), String> {
    let mut pending = std::mem::take(&mut analysis.registry.outside.elements.exported);
    let mut seen = HashSet::new();
    while !pending.is_empty() {
        let mut by_file: HashMap<String, Vec<(u32, Given)>> = HashMap::new();
        for given in pending
            .drain(..)
            .filter(|given| seen.insert((given.target, given.method.clone(), Rc::as_ptr(&given.fixed))))
        {
            let Some(places) = origins.places_of(analysis, &given.method)? else {
                // Code that loads the module as a whole may give the element to any parent.
                let (path, node) = &given.method;
                let spot = Spot {
                    node: *node,
                    placement: Placement::Held,
                    by_function: false,
                };
                let sites = analysis.registry.outside.elements.sites.entry(given.target);
                sites
                    .or_default()
                    .push(Site::new(path, Vec::new(), &spot, &given.fixed));
                continue;
            };
            for (path, node) in places {
                by_file.entry(path).or_default().push((node, given.clone()));
            }
        }
        for (path, places) in by_file {
            let table = analysis.table(&path)?;
            let nodes = walked(&table);
            let uses = Uses::new(&table, &nodes);
            for (node, given) in places {
                for spot in placements_from(
                    &uses,
                    Start {
                        node,
                        is_function: true,
                        is_held: true,
                    },
                ) {
                    let next = |method| Given {
                        method: (path.clone(), method),
                        ..given.clone()
                    };
                    let elements = &mut analysis.registry.outside.elements;
                    match spot.placement {
                        Placement::Method(method) => elements.given.push(next(method)),
                        Placement::Exported(function) => pending.push(next(function)),
                        _ if spot.by_function => {}
                        _ => {
                            let site = Site::new(&path, tags_around(&table, spot.node, node), &spot, &given.fixed);
                            elements.sites.entry(given.target).or_default().push(site);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
