use super::*;

fn validate_ids<'a>(kind: &str, ids: impl IntoIterator<Item = &'a str>) -> anyhow::Result<()> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        anyhow::ensure!(
            !id.trim().is_empty() && seen.insert(id.to_lowercase()),
            "Empty or duplicate {kind} ID: {id}"
        );
    }
    Ok(())
}

impl TftDataset {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.schema_version == DATASET_SCHEMA_VERSION,
            "Phiên bản dữ liệu lưu không tương thích"
        );
        anyhow::ensure!(
            !self.patch.trim().is_empty() && self.set_number > 0 && self.locale == "vi_VN",
            "Invalid dataset patch, set or locale"
        );
        anyhow::ensure!(
            !self.champions.is_empty()
                && !self.items.is_empty()
                && !self.traits.is_empty()
                && !self.augments.is_empty()
                && !self.comps.is_empty(),
            "Dataset is incomplete"
        );
        validate_ids("champion", self.champions.iter().map(|c| c.id.as_str()))?;
        validate_ids("item", self.items.iter().map(|c| c.id.as_str()))?;
        validate_ids("trait", self.traits.iter().map(|c| c.id.as_str()))?;
        validate_ids("augment", self.augments.iter().map(|c| c.id.as_str()))?;
        validate_ids("comp", self.comps.iter().map(|c| c.slug.as_str()))?;

        let mut codes = std::collections::HashSet::new();
        let mut orders = std::collections::HashSet::new();
        let mut planner = HashMap::new();
        for c in &self.champions {
            anyhow::ensure!(
                !c.name.trim().is_empty() && c.cost > 0,
                "Invalid champion: {}",
                c.id
            );
            anyhow::ensure!(
                c.icon_url.starts_with("https://"),
                "Missing champion icon URL: {}",
                c.id
            );
            anyhow::ensure!(
                c.team_code.len() == 3
                    && c.team_code != "000"
                    && c.team_code.bytes().all(|b| b.is_ascii_hexdigit())
                    && codes.insert(c.team_code.to_lowercase()),
                "Invalid or duplicate champion team code: {}",
                c.id
            );
            let order = c
                .planner_order
                .ok_or_else(|| anyhow::anyhow!("Missing planner order: {}", c.id))?;
            anyhow::ensure!(orders.insert(order), "Duplicate planner order: {order}");
            planner.insert(c.id.to_lowercase(), (order, c.team_code.clone()));
        }
        let components: std::collections::HashSet<_> = self
            .items
            .iter()
            .filter(|i| i.is_component)
            .map(|i| i.id.as_str())
            .collect();
        let mut recipe_pairs = std::collections::HashSet::new();
        for item in &self.items {
            anyhow::ensure!(
                !item.name.trim().is_empty() && item.recipe.len() == item.recipe_names.len(),
                "Invalid item: {}",
                item.id
            );
            anyhow::ensure!(
                item.icon_url.starts_with("https://"),
                "Missing item icon URL: {}",
                item.id
            );
            anyhow::ensure!(
                if item.is_component {
                    item.recipe.is_empty()
                } else {
                    item.recipe.len() == 2
                },
                "Invalid item recipe: {}",
                item.id
            );
            anyhow::ensure!(
                item.recipe
                    .iter()
                    .all(|id| components.contains(id.as_str())),
                "Unknown recipe component: {}",
                item.id
            );
            if let [first, second] = item.recipe.as_slice() {
                let mut pair = [first.as_str(), second.as_str()];
                pair.sort_unstable();
                anyhow::ensure!(recipe_pairs.insert(pair), "Duplicate recipe: {}", item.id);
            }
        }
        anyhow::ensure!(
            self.set_number != 19 || (components.len() == 10 && recipe_pairs.len() == 55),
            "Incomplete Set 19 item recipes"
        );
        for t in &self.traits {
            anyhow::ensure!(
                !t.name.trim().is_empty()
                    && t.breakpoints.iter().all(|n| *n > 0)
                    && t.breakpoints.windows(2).all(|p| p[0] < p[1]),
                "Invalid trait: {}",
                t.id
            );
            anyhow::ensure!(
                t.icon_url.starts_with("https://"),
                "Missing trait icon URL: {}",
                t.id
            );
        }
        anyhow::ensure!(
            self.augments.iter().all(|a| !a.name.trim().is_empty()
                && (a.icon_url.is_empty() || a.icon_url.starts_with("https://"))),
            "Augment metadata is invalid"
        );
        for c in &self.comps {
            anyhow::ensure!(
                !c.title.trim().is_empty() && !c.core_units.is_empty() && c.core_units.len() <= 28,
                "Invalid comp: {}",
                c.slug
            );
            for u in c.core_units.iter().chain(&c.early_units) {
                anyhow::ensure!(
                    !u.api_name.trim().is_empty()
                        && !u.name.trim().is_empty()
                        && (1..=3).contains(&u.stars)
                        && u.board_index.is_none_or(|n| (0..28).contains(&n)),
                    "Invalid unit in comp {}",
                    c.slug
                );
            }
            let units: Vec<_> = c.core_units.iter().map(|u| u.api_name.as_str()).collect();
            anyhow::ensure!(
                c.team_planner_code == encode_team_planner_code(&units, &planner, self.set_number),
                "Invalid or partial team code: {}",
                c.slug
            );
            if let Some(s) = &c.stats {
                anyhow::ensure!(
                    s.avg_place.is_finite()
                        && (1.0..=8.0).contains(&s.avg_place)
                        && s.top4_rate.is_finite()
                        && (0.0..=100.0).contains(&s.top4_rate)
                        && s.win_rate.is_finite()
                        && (0.0..=100.0).contains(&s.win_rate),
                    "Invalid statistics: {}",
                    c.slug
                );
            }
        }
        Ok(())
    }
}
