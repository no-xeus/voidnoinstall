-- nvim-treesitter "main" branch: parsers are compiled with tree-sitter-cli
-- and need a C compiler (gcc or CC=clang).
local parsers = {
  "java", "c", "cpp", "rust", "odin", "markdown", "markdown_inline", "typst",
  "lua", "vim", "vimdoc", "query", "toml", "json", "yaml", "bash",
  "make", "cmake", "groovy", "kotlin", "xml", "gitcommit", "diff",
}

return {
  "nvim-treesitter/nvim-treesitter",
  branch = "main",
  lazy = false,
  build = ":TSUpdate",
  config = function()
    require("nvim-treesitter").install(parsers)

    vim.api.nvim_create_autocmd("FileType", {
      callback = function(args)
        if pcall(vim.treesitter.start, args.buf) then
          vim.bo[args.buf].indentexpr = "v:lua.require'nvim-treesitter'.indentexpr()"
        end
      end,
    })
  end,
}
