use anyhow::Result;
use brush_parser::{Parser, ParserOptions, SourceInfo, ast::Program};

pub(crate) fn preprocess(inp: &str) -> Result<Option<Program>> {
    if inp.trim().is_empty() {
        return Ok(None);
    }

    let options = ParserOptions::default();
    let source_info = SourceInfo {
        source: "main".to_string(),
    };

    let mut parser = Parser::new(inp.as_bytes(), &options, &source_info);
    let ast = parser.parse_program()?;

    Ok(Some(ast))
}
