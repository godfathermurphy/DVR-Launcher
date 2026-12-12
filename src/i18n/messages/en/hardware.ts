export default {
  label: "Graphics features",
  value: {
    ready: "Ready",
    missing: "Missing",
  },
  ready: "Has the graphics features this build needs",
  unknown: "Not read on this PC",
  headline: "This PC lacks a graphics feature this build needs",
  
  need: {
    mesh: "Needs a newer graphics card: GeForce GTX 16 or RTX, Radeon RX 6000, Intel Arc, or later",
    driver: "Needs a newer graphics driver",
    rebarCard: "Needs a GeForce RTX 30 or newer card, for Resizable BAR",
    windows: "Needs Windows 11 24H2 and Resizable BAR",
    rebar: "Needs Resizable BAR, turned on in the PC's BIOS",
  },
} as const
