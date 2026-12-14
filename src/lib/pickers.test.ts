import { afterEach, describe, expect, it, vi } from "vitest"

const open = vi.fn()
const save = vi.fn()
const error = vi.fn()
vi.mock("@tauri-apps/plugin-dialog", () => ({ open, save }))
vi.mock("sonner", () => ({ toast: { error } }))

async function apiInTauri() {
  vi.resetModules()
  vi.stubGlobal("window", { __TAURI_INTERNALS__: {} })
  return import("./api")
}

afterEach(() => {
  open.mockReset()
  save.mockReset()
  error.mockReset()
  vi.unstubAllGlobals()
})

describe("file pickers", () => {
  it("return the chosen path", async () => {
    open.mockResolvedValue("D:\\Games\\GTA VI")
    const { pickFolder } = await apiInTauri()
    await expect(pickFolder("Game folder")).resolves.toBe("D:\\Games\\GTA VI")
    expect(error).not.toHaveBeenCalled()
  })

  it("tell the player when Windows' picker fails instead of failing quietly", async () => {
    open.mockRejectedValue("dialog failed")
    save.mockRejectedValue("dialog failed")
    const { pickFile, pickFolder, saveFile } = await apiInTauri()
    await expect(pickFolder("Game folder")).resolves.toBeNull()
    await expect(pickFile("Zip", [{ name: "Zip", extensions: ["zip"] }])).resolves.toBeNull()
    await expect(saveFile("Export", "preset.json", [])).resolves.toBeNull()
    await vi.waitFor(() => expect(error).toHaveBeenCalledTimes(3))
    expect(error).toHaveBeenCalledWith("dialog failed")
  })
})
