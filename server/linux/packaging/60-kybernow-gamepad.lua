-- KyberNow Station pour Linux : la même règle que 60-kybernow-gamepad.conf,
-- dans la langue de WirePlumber 0.4 (Ubuntu 24.04, Debian 12). Les versions
-- 0.5 et suivantes ne lisent pas ce fichier, et celles-ci ignorent l'autre.
if alsa_monitor and alsa_monitor.rules then
  table.insert(alsa_monitor.rules, {
    matches = { {
      { "device.bus-path", "matches", "*vhci_hcd*" },
      { "device.vendor.id", "equals", "0x054c" },
      { "device.product.id", "equals", "0x0ce6" },
    } },
    apply_properties = {
      ["device.name"] = "alsa_card.kybernow-dualsense",
      ["api.alsa.use-ucm"] = false,
      ["device.profile"] = "output:analog-surround-40",
    },
  })
  table.insert(alsa_monitor.rules, {
    matches = {
      { { "node.name", "matches", "alsa_output.kybernow-dualsense*" } },
      { { "node.name", "matches", "alsa_input.kybernow-dualsense*" } },
    },
    apply_properties = { ["priority.session"] = 1, ["priority.driver"] = 1 },
  })
end
