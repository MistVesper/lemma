use std::collections::BTreeMap;

use lemma_core::ToolSpec;

use crate::tool::Tool;

/// Registry storing the tools enabled for an `E` environment.
#[derive(Debug)]
pub struct ToolRegistry<E> {
    tools: BTreeMap<String, Box<dyn Tool<E>>>,
}

impl<E> ToolRegistry<E> {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a tool under its wire name.
    pub fn register(&mut self, tool: impl Tool<E> + 'static) {
        let name = tool.spec().name;
        self.tools.insert(name, Box::new(tool));
    }

    /// Looks up a tool by wire name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&dyn Tool<E>> {
        self.tools.get(name).map(Box::as_ref)
    }

    /// Returns specifications of all registered tools ordered by name, so that every request
    /// starts with the same cacheable prompt prefix.
    #[must_use]
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools.values().map(|t| t.spec()).collect()
    }
}

impl<E> Default for ToolRegistry<E> {
    fn default() -> Self {
        Self {
            tools: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use lemma_workspace::LocalExecEnv;

    use crate::builtin::{ReadFileTool, ShellTool, WriteFileTool};

    use super::ToolRegistry;

    #[test]
    fn specs_are_ordered_by_name_whatever_the_registration_order() {
        let mut registry = ToolRegistry::<LocalExecEnv>::new();
        registry.register(WriteFileTool);
        registry.register(ShellTool);
        registry.register(ReadFileTool);

        let names: Vec<_> = registry.specs().into_iter().map(|spec| spec.name).collect();

        assert_eq!(names, ["read_file", "shell", "write_file"]);
    }
}
