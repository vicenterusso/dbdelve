//! The SQL the query editor frames, prompts for and runs. Keep only byte
//! ranges between cursor moves, never the parse trees or a copy of the text.

use std::collections::BTreeMap;
use std::ops::Range;

use tree_sitter::{Node, Tree};

use super::{
    Buffer, Engine, Syntax, as_grammar_reads, batch_repeats, batches, batches_on,
    collect_statements, one_batch, parsed_statements, queued_statements, tsql_buffer,
};

/// Only the editor looks inside a transaction. The gates and the editor's
/// implied semicolons still need the top-level units of [`Buffer`].
#[derive(Default)]
pub(crate) struct RunBuffer {
    statements: Vec<Range<usize>>,
    transactions: BTreeMap<usize, usize>,
    subqueries: Vec<Range<usize>>,
    terminated: Vec<usize>,
    commands: Option<Buffer>,
}

impl RunBuffer {
    pub(crate) fn new(engine: Engine, sql: &str) -> Self {
        let mut runs = Self::default();
        match engine.syntax() {
            Syntax::Sql if batches_on(engine) => {
                for batch in batches(sql) {
                    let start = batch.start;
                    let (statements, tree) = tsql_buffer(sql, batch);
                    runs.add_sql(statements, tree, &sql[start..], start);
                }
            }
            Syntax::Sql => {
                let masked = as_grammar_reads(engine, sql);
                let (statements, tree) = parsed_statements(&masked);
                runs.add_sql(statements, tree, &masked, 0);
            }
            Syntax::Mongo | Syntax::Redis => runs.commands = Some(Buffer::for_engine(engine, sql)),
        }
        runs.include_terminators(sql);
        runs
    }

    fn add_sql(
        &mut self,
        statements: Vec<Range<usize>>,
        tree: Option<Tree>,
        sql: &str,
        base: usize,
    ) {
        let Some(tree) = tree else { return };
        let root = tree.root_node();
        let mut cursor = root.walk();
        let mut nodes = root.named_children(&mut cursor).peekable();
        for mut range in statements {
            // An unfinished BEGIN can put several statements and the comments
            // between them in one ERROR. Only peel off actual comment nodes.
            while sql[range.start - base..range.end - base].starts_with(['-', '/'])
                && let Some(comment) =
                    root.named_descendant_for_byte_range(range.start - base, range.start - base + 1)
                && matches!(comment.kind(), "comment" | "marginalia")
                && base + comment.end_byte() <= range.end
            {
                range.start =
                    range.end - sql[comment.end_byte()..range.end - base].trim_start().len();
            }
            if range.is_empty() {
                continue;
            }
            while nodes
                .next_if(|node| base + node.start_byte() < range.start)
                .is_some()
            {}
            let Some(node) = nodes.next_if(|node| {
                base + node.start_byte() == range.start && base + node.end_byte() <= range.end
            }) else {
                self.statements.push(range);
                continue;
            };
            if matches!(node.kind(), "transaction" | "statement")
                && sql[node.byte_range()].contains('(')
            {
                self.add_subqueries(node, base);
            }
            if node.kind() != "transaction" {
                self.statements.push(range);
                continue;
            }
            // Reuse the outer splitter: a recovered WHERE belongs to the
            // preceding UPDATE, but a recovered SAVEPOINT ending in ';' does not.
            let mut parts = collect_statements(node, sql);
            if let Some(end) = parts.last_mut() {
                // COMMIT WORK, for example, leaves WORK just outside the node.
                end.end = range.end - base;
            }
            self.transactions.insert(range.start, range.end);
            self.statements
                .extend(parts.into_iter().map(|r| base + r.start..base + r.end));
        }
    }

    // Only a subquery or the body of a CTE stands on its own. A SELECT in
    // a UNION shares the set's clauses, and a procedural block stays whole.
    fn add_subqueries(&mut self, statement: Node, base: usize) {
        let mut cursor = statement.walk();
        loop {
            let node = cursor.node();
            // Bind parameters can be ERRORs within an otherwise complete
            // subquery. Rejecting the node would run the enclosing write.
            if node.kind() == "subquery"
                && let Some(first) = node.named_child(0)
                && let Some(last) = node.named_child(node.named_child_count() as u32 - 1)
            {
                self.subqueries
                    .push(base + first.start_byte()..base + last.end_byte());
            } else if node.kind() == "statement" && node.parent().is_some_and(|p| p.kind() == "cte")
            {
                self.subqueries
                    .push(base + node.start_byte()..base + node.end_byte());
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return;
                }
            }
        }
    }

    fn include_terminators(&mut self, sql: &str) {
        self.terminated = self
            .statements
            .iter()
            .filter(|r| sql.as_bytes().get(r.end) == Some(&b';'))
            .map(|r| r.end + 1)
            .collect();
    }

    /// A selection inside one statement stays verbatim. Crossing into another
    /// extends both ends to cover the complete statements. With just a caret,
    /// only the opening command takes the whole transaction.
    pub(crate) fn target(&self, selection: Range<usize>) -> Option<Range<usize>> {
        if !selection.is_empty() {
            let touched = self.touched(&selection);
            if let [first, .., last] = touched {
                return Some(selection.start.min(first.start)..selection.end.max(last.end));
            }
            return Some(selection);
        }
        let offset = selection.start;
        if let Some(commands) = &self.commands {
            return commands.statement_at(offset);
        }
        // A caret immediately after ';' still finishes that statement. At
        // '...;SELECT', the first byte of SELECT belongs to the new one.
        let after = self.statements.partition_point(|r| r.start <= offset);
        let range = self.statements.get(after.checked_sub(1)?)?;
        if range.end < offset && self.terminated.binary_search(&offset).is_err() {
            return None;
        }
        let before = self.subqueries.partition_point(|r| r.start <= offset);
        if let Some(inner) = self.subqueries[..before]
            .iter()
            .rev()
            .take_while(|r| r.start >= range.start)
            .find(|r| offset <= r.end)
        {
            return Some(inner.clone());
        }
        let end = self
            .transactions
            .get(&range.start)
            .copied()
            .unwrap_or(range.end);
        Some(range.start..end)
    }

    /// A selected prefix of an UPDATE can parse as a whole statement
    /// while leaving its WHERE outside the selection. Never splice there.
    pub(crate) fn whole_statement(&self, selection: Range<usize>) -> Option<Range<usize>> {
        let target = self.target(selection)?;
        let [statement] = self.touched(&target) else {
            return None;
        };
        (target.start <= statement.start && statement.end <= target.end).then(|| statement.clone())
    }

    fn touched(&self, selection: &Range<usize>) -> &[Range<usize>] {
        let start = self
            .statements
            .partition_point(|r| r.end <= selection.start);
        let end = self.statements.partition_point(|r| r.start < selection.end);
        &self.statements[start..end]
    }

    /// A complete transaction is still one submission. A selection starting
    /// or ending inside one must never bring along the rest of that transaction.
    pub(crate) fn queue(
        &self,
        engine: Engine,
        sql: &str,
        selection: Range<usize>,
    ) -> Vec<Range<usize>> {
        if self.commands.is_some() || batches_on(engine) {
            return queued_statements(engine, sql, Some(selection));
        }
        let mut units = Vec::new();
        let mut rest = self.touched(&selection);
        while let Some((first, tail)) = rest.split_first() {
            if let Some(&end) = self.transactions.get(&first.start)
                && end <= selection.end
            {
                units.push(first.start..end);
                rest = &tail[tail.partition_point(|r| r.start < end)..];
            } else {
                units.push(first.clone());
                rest = tail;
            }
        }
        units
    }

    /// The statement to run and where it begins in the buffer.
    pub(crate) fn sql_to_run(
        &self,
        engine: Engine,
        sql: &str,
        selection: Range<usize>,
    ) -> Option<Result<(usize, String), String>> {
        let range = self.target(selection.clone())?;
        if !selection.is_empty() {
            let selected = &sql[range.clone()];
            return match one_batch(engine, selected) {
                Ok(batch) if batch.trim().is_empty() => None,
                // Past the empty case, `one_batch` hands back a slice of the
                // selection, so the two pointers say where in it the batch sits.
                Ok(batch) => Some(Ok((
                    range.start + (batch.as_ptr() as usize - selected.as_ptr() as usize),
                    batch.to_string(),
                ))),
                Err(message) => Some(Err(message)),
            };
        }

        Some(batch_repeats(engine, sql, range.end).map(|()| (range.start, sql[range].to_string())))
    }
}
