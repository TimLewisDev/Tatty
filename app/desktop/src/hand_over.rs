//! What the buttons that lead to Claude need: the pages of a feature, the message that
//! hands it over, and the projects that can get it.

use std::collections::HashSet;

use plan_reader::{ClaudeProject, Feature, Progress, Project, Status, UnitState};
use serde::Serialize;

/// The pages of Claude that belong to a feature, and how to hand it over.
#[derive(Serialize)]
pub(crate) struct ClaudeView {
    /// The page of the project.
    pub(crate) project: String,
    /// The page of the planning thread.
    pub(crate) thread: Option<String>,
    /// The projects that can get it. The feature's own is the first.
    pub(crate) hand_over: Vec<HandOverView>,
    /// Why it can't move to another project now, in words.
    pub(crate) stays: Option<&'static str>,
}

/// A project that can get the feature.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct HandOverView {
    pub(crate) name: String,
    pub(crate) address: String,
    /// What to paste into its chat.
    pub(crate) message: String,
}

/// What a message asks for.
enum Moment<'a> {
    Plan,
    /// Also asks for the go-ahead.
    Split,
    Build,
    /// To another project than the one with this name.
    MoveFrom(&'a str),
}

/// `None` if the feature is finished, or if its plan names no project. `projects` are all
/// that have plans.
pub(crate) fn claude_view(feature: &Feature, projects: &[Project]) -> Option<ClaudeView> {
    let own = feature.claude.as_ref()?;
    let moment = match (&feature.status, &feature.progress) {
        (Status::Draft { .. }, _) => Moment::Plan,
        (_, Some(Progress::NotSplit)) => Moment::Split,
        (_, Some(Progress::Known(progress))) if !progress.go_ahead => Moment::Split,
        _ => Moment::Build,
    };
    let stays = stays(feature);
    let others = match stays {
        Some(_) => Vec::new(),
        None => other_projects(feature, own, projects),
    };
    let to = |project: &ClaudeProject, moment| HandOverView {
        name: project.name.clone(),
        address: project.address.clone(),
        message: message(moment, &feature.called),
    };
    let mut hand_over = vec![to(own, moment)];
    hand_over.extend(
        others
            .into_iter()
            .map(|other| to(other, Moment::MoveFrom(&own.name))),
    );
    Some(ClaudeView {
        project: own.address.clone(),
        thread: own.planning_thread.clone(),
        hand_over,
        stays,
    })
}

/// The message that asks a project to carry on with the feature that is `called` this.
fn message(moment: Moment, called: &str) -> String {
    match moment {
        Moment::Plan => format!("Carry on planning this feature: /tatty-plan {called}"),
        Moment::Split => format!(
            "Split this feature into units, or ask me for the go-ahead: /tatty-breakdown {called}"
        ),
        Moment::Build => format!("Continue: /tatty-build {called}"),
        Moment::MoveFrom(name) => format!(
            "Move this feature here from my project \"{name}\", and carry on with it: \
             /tatty-plan {called}, move it here"
        ),
    }
}

/// Why the feature can't move to another project now. The skills refuse it then too.
fn stays(feature: &Feature) -> Option<&'static str> {
    if feature.waits_for_approval {
        return Some("It can move to another project once the approval is through.");
    }
    match &feature.progress {
        Some(Progress::Known(progress)) => {
            let has_open_unit = progress.units.iter().any(|unit| match unit.state {
                UnitState::Building
                | UnitState::OutOfDate
                | UnitState::NeedsFix
                | UnitState::WaitsForYou
                | UnitState::MergesByItself => true,
                UnitState::Waiting | UnitState::Ready | UnitState::Merged => false,
            });
            has_open_unit.then_some(
                "It can move to another project once no unit is being built or waits to be merged.",
            )
        }
        Some(Progress::Unknown { .. } | Progress::Unreadable(_)) => {
            Some("It can move to another project once Tatty knows how far its units are.")
        }
        Some(Progress::NotSplit) | None => None,
    }
}

/// The other projects that unfinished plans of the same owner name, each once and by name.
fn other_projects<'a>(
    feature: &Feature,
    own: &ClaudeProject,
    projects: &'a [Project],
) -> Vec<&'a ClaudeProject> {
    let Some(owner) = &feature.owner else {
        return Vec::new();
    };
    let is_owners = |other: &&Feature| {
        let other = other.owner.as_ref();
        other.is_some_and(|other| other.eq_ignore_ascii_case(owner))
    };
    let mut others: Vec<_> = projects
        .iter()
        .flat_map(|project| &project.features)
        .filter(is_owners)
        .filter_map(|other| other.claude.as_ref())
        .collect();
    others.sort_by_key(|other| (other.name.to_lowercase(), &other.name, &other.address));
    let mut listed = HashSet::from([own.address.as_str()]);
    others.retain(|other| listed.insert(&other.address));
    others
}

#[cfg(test)]
mod tests {
    use plan_reader::{FeatureProgress, Unit};

    use super::*;

    const APPROVAL: &str = "It can move to another project once the approval is through.";
    const OPEN_UNIT: &str =
        "It can move to another project once no unit is being built or waits to be merged.";
    const NOT_KNOWN: &str =
        "It can move to another project once Tatty knows how far its units are.";

    fn claude(name: &str, id: &str) -> Option<ClaudeProject> {
        Some(ClaudeProject {
            name: name.into(),
            address: format!("https://claude.ai/code/project/{id}"),
            planning_thread: None,
        })
    }

    /// A draft of Sam's that belongs to the project "Garden".
    fn draft() -> Feature {
        Feature {
            name: "GDN-4 Watering".into(),
            called: "GDN-4".into(),
            status: Status::Draft { stage: None },
            links: Vec::new(),
            progress: None,
            owner: Some("sam".into()),
            claude: claude("Garden", "chan_garden"),
            waits_for_approval: false,
        }
    }

    fn signed_off(progress: Progress) -> Feature {
        Feature {
            status: Status::SignedOff { date: None },
            progress: Some(progress),
            ..draft()
        }
    }

    /// Split into units with these states.
    fn known(go_ahead: bool, states: &[UnitState]) -> Progress {
        let units = states.iter().map(|&state| Unit {
            id: "WU1".into(),
            name: "The first bed".into(),
            state,
            waits: Vec::new(),
            address: None,
            thread: None,
            checks: None,
            conflict: None,
            left: Vec::new(),
        });
        Progress::Known(FeatureProgress {
            repository: "acme/garden".into(),
            units: units.collect(),
            go_ahead,
            approval: None,
            got: 0,
            current: true,
        })
    }

    fn unknown() -> Progress {
        Progress::Unknown {
            repository: "acme/garden".into(),
        }
    }

    /// Two projects of plans, one with the feature itself and one with these others.
    fn plans(feature: &Feature, others: Vec<Feature>) -> [Project; 2] {
        let project = |name: &str, features| Project {
            name: name.into(),
            features,
        };
        [
            project("Garden", vec![feature.clone()]),
            project("Kitchen", others),
        ]
    }

    /// What the feature offers beside another one of Sam's, which belongs to "Weather".
    fn beside_weather(feature: &Feature) -> ClaudeView {
        let weather = Feature {
            claude: claude("Weather", "chan_weather"),
            ..draft()
        };
        claude_view(feature, &plans(feature, vec![weather])).unwrap()
    }

    #[test]
    fn the_message_fits_how_far_the_feature_is() {
        let split =
            "Split this feature into units, or ask me for the go-ahead: /tatty-breakdown GDN-4";
        let build = "Continue: /tatty-build GDN-4";
        for (feature, expected) in [
            (draft(), "Carry on planning this feature: /tatty-plan GDN-4"),
            (signed_off(Progress::NotSplit), split),
            (signed_off(known(false, &[UnitState::Waiting])), split),
            (signed_off(known(true, &[UnitState::Ready])), build),
            (signed_off(known(true, &[UnitState::Building])), build),
            (signed_off(unknown()), build),
            (signed_off(Progress::Unreadable("why".into())), build),
        ] {
            let view = beside_weather(&feature);
            assert_eq!(view.hand_over[0].message, expected, "{feature:?}");
        }
    }

    #[test]
    fn another_project_is_asked_to_take_the_feature_on() {
        for feature in [
            draft(),
            signed_off(Progress::NotSplit),
            signed_off(known(true, &[UnitState::Merged, UnitState::Ready])),
        ] {
            let other = &beside_weather(&feature).hand_over[1];
            assert_eq!(other.name, "Weather");
            assert_eq!(
                other.message,
                "Move this feature here from my project \"Garden\", and carry on with it: \
                 /tatty-plan GDN-4, move it here"
            );
        }
    }

    #[test]
    fn a_feature_without_an_identifier_goes_by_its_project_and_name() {
        let view = beside_weather(&Feature {
            name: "Watering".into(),
            called: "Garden/Watering".into(),
            ..draft()
        });
        let messages: Vec<_> = view.hand_over.iter().map(|to| &to.message).collect();
        assert_eq!(
            messages,
            [
                "Carry on planning this feature: /tatty-plan Garden/Watering",
                "Move this feature here from my project \"Garden\", and carry on with it: \
                 /tatty-plan Garden/Watering, move it here",
            ]
        );
    }

    #[test]
    fn offers_its_own_project_first_and_each_other_one_of_the_owner_once() {
        let other = |name: &str, id: &str, owner: Option<&str>| Feature {
            claude: claude(name, id),
            owner: owner.map(str::to_owned),
            ..draft()
        };
        let feature = draft();
        let others = vec![
            other("Weather", "chan_weather", Some("sam")),
            other("beds", "chan_beds", Some("SAM")),
            // The same pages under other names.
            other("Weather again", "chan_weather", Some("sam")),
            other("A garden", "chan_garden", Some("sam")),
            other("Robin's", "chan_robin", Some("robin")),
            other("Nobody's", "chan_nobody", None),
            // A finished feature has no project here.
            Feature {
                status: Status::Shipped { date: None },
                claude: None,
                ..draft()
            },
        ];
        let offered = |feature: &Feature| {
            let view = claude_view(feature, &plans(feature, others.clone())).unwrap();
            assert_eq!(view.stays, None);
            let named = |to: HandOverView| (to.name, to.address);
            view.hand_over.into_iter().map(named).collect::<Vec<_>>()
        };
        let page = |name: &str, id: &str| {
            let address = format!("https://claude.ai/code/project/{id}");
            (name.to_owned(), address)
        };
        assert_eq!(
            offered(&feature),
            [
                page("Garden", "chan_garden"),
                page("beds", "chan_beds"),
                page("Weather", "chan_weather"),
            ]
        );
        // Without an owner, nobody knows whose projects to offer.
        let nobodys = Feature {
            owner: None,
            ..draft()
        };
        assert_eq!(offered(&nobodys), [page("Garden", "chan_garden")]);
    }

    #[test]
    fn offers_only_its_own_project_while_it_cannot_move() {
        let waits = |feature| Feature {
            waits_for_approval: true,
            ..feature
        };
        let mut cases = vec![
            (waits(draft()), APPROVAL),
            // The approval is named first.
            (
                waits(signed_off(known(true, &[UnitState::Building]))),
                APPROVAL,
            ),
            (signed_off(unknown()), NOT_KNOWN),
            (signed_off(Progress::Unreadable("why".into())), NOT_KNOWN),
        ];
        for state in [
            UnitState::Building,
            UnitState::OutOfDate,
            UnitState::NeedsFix,
            UnitState::WaitsForYou,
            UnitState::MergesByItself,
        ] {
            let units = [UnitState::Merged, state, UnitState::Waiting];
            cases.push((signed_off(known(true, &units)), OPEN_UNIT));
        }
        for (feature, reason) in cases {
            let view = beside_weather(&feature);
            assert_eq!(view.stays, Some(reason), "{feature:?}");
            let names: Vec<_> = view.hand_over.iter().map(|to| &to.name).collect();
            assert_eq!(names, ["Garden"], "{feature:?}");
        }
    }

    #[test]
    fn can_move_while_no_unit_is_open() {
        let units = [UnitState::Merged, UnitState::Ready, UnitState::Waiting];
        for feature in [
            draft(),
            signed_off(Progress::NotSplit),
            signed_off(known(false, &units)),
            signed_off(known(true, &units)),
        ] {
            let view = beside_weather(&feature);
            assert_eq!(view.stays, None, "{feature:?}");
            assert_eq!(view.hand_over.len(), 2, "{feature:?}");
        }
    }
}
