export default {
  phase: {
    receiving: "Downloading",
    resolving: "Unpacking",
    checking_out: "Writing files",
    compiling: "Building",
    translating: "Preparing shaders",
    pipelines: "Preparing pipelines",
    storing: "Storing pipelines",
    copying: "Copying shaders",
  },
  count: "{phase} · {done} of {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} could not be made", other: "{count} could not be made" },
} as const
