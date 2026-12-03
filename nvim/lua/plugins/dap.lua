return {
  "mfussenegger/nvim-dap",
  dependencies = {
    "rcarriga/nvim-dap-ui",
    "nvim-neotest/nvim-nio",
    "theHamsta/nvim-dap-virtual-text",
  },
  keys = {
    { "<F5>", function() require("dap").continue() end, desc = "Debug: continue" },
    { "<F10>", function() require("dap").step_over() end, desc = "Debug: step over" },
    { "<F11>", function() require("dap").step_into() end, desc = "Debug: step into" },
    { "<F12>", function() require("dap").step_out() end, desc = "Debug: step out" },
    { "<leader>db", function() require("dap").toggle_breakpoint() end, desc = "Toggle breakpoint" },
    { "<leader>dB", function() require("dap").set_breakpoint(vim.fn.input("Condition: ")) end, desc = "Conditional breakpoint" },
    { "<leader>dr", function() require("dap").repl.toggle() end, desc = "REPL" },
    { "<leader>dl", function() require("dap").run_last() end, desc = "Run last" },
    { "<leader>dt", function() require("dap").terminate() end, desc = "Terminate" },
    { "<leader>du", function() require("dapui").toggle() end, desc = "Toggle UI" },
  },
  config = function()
    local dap, dapui = require("dap"), require("dapui")
    dapui.setup()
    require("nvim-dap-virtual-text").setup({})

    dap.listeners.before.attach.dapui = function() dapui.open() end
    dap.listeners.before.launch.dapui = function() dapui.open() end
    dap.listeners.before.event_terminated.dapui = function() dapui.close() end
    dap.listeners.before.event_exited.dapui = function() dapui.close() end

    -- C / C++ / Odin via LLVM's lldb-dap (from the system lldb package).
    -- Build with debug info first: clang -g, or `odin build . -debug`.
    dap.adapters.lldb = { type = "executable", command = "lldb-dap", name = "lldb" }
    local lldb = {
      {
        name = "Launch executable",
        type = "lldb",
        request = "launch",
        program = function()
          return vim.fn.input("Executable: ", vim.fn.getcwd() .. "/", "file")
        end,
        cwd = "${workspaceFolder}",
        stopOnEntry = false,
        args = {},
      },
    }
    dap.configurations.c = lldb
    dap.configurations.cpp = lldb
    dap.configurations.odin = lldb
    -- Java: configured by nvim-jdtls (ftplugin/java.lua)
    -- Rust: configured by rustaceanvim (:RustLsp debuggables)
  end,
}
