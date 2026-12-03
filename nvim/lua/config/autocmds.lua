local au = vim.api.nvim_create_autocmd

au("TextYankPost", {
  callback = function() vim.hl.on_yank() end,
})

-- 2-space indent for these filetypes
au("FileType", {
  pattern = { "lua", "markdown", "typst", "json", "yaml" },
  callback = function()
    vim.bo.shiftwidth = 2
    vim.bo.tabstop = 2
  end,
})

-- LSP keymaps, set whenever any server attaches.
-- Built-ins already exist: K hover, grn rename, gra code action,
-- grr references, gri implementation, gO symbols, <C-s> signature (insert).
au("LspAttach", {
  callback = function(args)
    local buf = args.buf
    local map = function(lhs, rhs, desc) vim.keymap.set("n", lhs, rhs, { buffer = buf, desc = desc }) end
    map("gd", vim.lsp.buf.definition, "Go to definition")
    map("gD", vim.lsp.buf.declaration, "Go to declaration")
    map("gy", vim.lsp.buf.type_definition, "Go to type definition")
    map("<leader>ca", vim.lsp.buf.code_action, "Code action")
    map("<leader>cr", vim.lsp.buf.rename, "Rename")
    map("<leader>th", function()
      vim.lsp.inlay_hint.enable(not vim.lsp.inlay_hint.is_enabled({ bufnr = buf }), { bufnr = buf })
    end, "Toggle inlay hints")
  end,
})
