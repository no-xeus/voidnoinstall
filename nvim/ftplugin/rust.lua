local map = function(lhs, cmd, desc)
  vim.keymap.set("n", lhs, function() vim.cmd.RustLsp(cmd) end, { buffer = true, desc = desc })
end

map("<leader>rr", "runnables", "Runnables")
map("<leader>rd", "debuggables", "Debuggables")
map("<leader>rt", "testables", "Testables")
map("<leader>re", "expandMacro", "Expand macro")
map("<leader>rc", "openCargo", "Open Cargo.toml")
map("<leader>rx", "explainError", "Explain error")
map("<leader>ca", "codeAction", "Code action (rust)")
