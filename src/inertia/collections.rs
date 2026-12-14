use crate::{MarkdownCollection, Taxonomy};

impl MarkdownCollection {
    /// Include these additional top-level front matter fields in entries and listing summaries.
    /// Each selected field, including any nested values, is public.
    pub fn inertia_fields(mut self, fields: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.public_fields = fields.into_iter().map(Into::into).collect();
        self
    }

    /// Render entries with a fixed Inertia component.
    pub fn inertia(mut self, component: impl Into<String>) -> Self {
        self.entry_component = Some(component.into());
        self.selected_entries_only = false;
        self
    }

    /// Use Inertia only for entries whose `template` names this component.
    /// Other entries keep the collection's default MiniJinja view.
    pub fn inertia_template(mut self, component: impl Into<String>) -> Self {
        self.entry_component = Some(component.into());
        self.selected_entries_only = true;
        self
    }

    /// Render the collection listing and its pagination with Inertia.
    pub fn index_inertia(self, path: impl Into<String>, component: impl Into<String>) -> Self {
        let component = component.into();
        let mut collection = self.index(path, &component);
        collection.index_component = Some(component);
        collection
    }

    pub(crate) fn uses_inertia(&self) -> bool {
        self.entry_component.is_some()
            || self.index_component.is_some()
            || self.taxonomies.iter().any(|t| t.inertia)
    }
}

impl Taxonomy {
    /// Render the term index and individual term pages with Inertia.
    pub fn inertia_views(self, list: impl Into<String>, term: impl Into<String>) -> Self {
        let mut taxonomy = self.views(list, term);
        taxonomy.inertia = true;
        taxonomy
    }
}
