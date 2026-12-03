-- Filetypes not listed (java, odin, typst) are formatted by their LSP.
return {
  "stevearc/conform.nvim",
  event = "BufWritePre",
  cmd = "ConformInfo",
  keys = {
    { "<leader>cf", function() require("conform").format({ async = true }) end, desc = "Format buffer" },
  },
  opts = {
    formatters_by_ft = {
      c = { "clang_format" },
      cpp = { "clang_format" },
      rust = { "rustfmt" },
      lua = { "stylua" },
      markdown = { "prettier" },
    },
    default_format_opts = { lsp_format = "fallback" },
    format_on_save = { timeout_ms = 1500, lsp_format = "fallback" },
  },
}
