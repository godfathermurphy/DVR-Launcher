import type { CoopMod, StoriesView, StoryInfo, StoryPreview } from "@/lib/types"

const now = () => Math.floor(Date.now() / 1000)
const GAME = "b99f876b74d4a77f"

const stories: StoryInfo[] = [
  {
    id: "1765900000000000000",
    name: "Co-op with Kai",
    kind: "copy",
    made: now() - 86_400 * 2,
    played: now() - 3_600 * 3,
    from: null,
    family: "vodka",
    port: "VODKA",
    build: "v0.7.3",
    game: GAME,
    slots: [{ name: "Slot01", display: "Chapter 2 · Boat mission", modified: now() - 3_600 * 3, bytes: 1_843_200, healthy: true }],
    bytes: 1_900_000,
  },
]

let open: string | null = null

export function mockCoop(): CoopMod[] {
  return new URLSearchParams(location.search).get("coop") === "on" ? [{ id: "viceLink", name: "Vice Link" }] : []
}

export function mockStories(): StoriesView {
  return { stories: [...stories].sort((a, b) => (b.played ?? b.made) - (a.played ?? a.made)), open, coop: mockCoop() }
}

function checkName(name: string, except?: string): string {
  const clean = name.split(/\s+/).filter(Boolean).join(" ")
  if (!clean || [...clean].length > 40) throw new Error("The story could not be changed: Give the story a name of 1 to 40 characters.")
  if (stories.some((s) => s.id !== except && s.name.toLowerCase() === clean.toLowerCase())) throw new Error("The story could not be changed: Another story already has this name.")
  return clean
}

export function mockStoryCreate(name: string, from: "mine" | "fresh" | "story", source?: string): StoryInfo {
  const base = from === "story" ? stories.find((s) => s.id === source) : undefined
  if (from === "story" && !base) throw new Error("The story could not be changed: This story is no longer here.")
  const story: StoryInfo = {
    id: String(Date.now() * 1_000_000),
    name: checkName(name),
    kind: from === "fresh" ? "fresh" : "copy",
    made: now(),
    played: null,
    from: null,
    family: "vodka",
    port: "VODKA",
    build: "v0.7.3",
    game: GAME,
    slots: from === "fresh" ? [] : base?.slots ?? [{ name: "Slot01", display: "Chapter 3 · Leonida Keys", modified: now() - 3_600, bytes: 1_843_200, healthy: true }],
    bytes: from === "fresh" ? 0 : 1_900_000,
  }
  stories.push(story)
  return story
}

export function mockStoryRename(id: string, name: string): StoryInfo {
  const story = stories.find((s) => s.id === id)
  if (!story) throw new Error("The story could not be changed: This story is no longer here.")
  story.name = checkName(name, id)
  return story
}

export function mockStoryDelete(id: string) {
  if (open === id) throw new Error("The story could not be changed: A story is still in the game. Close the game, then try again.")
  const at = stories.findIndex((s) => s.id === id)
  if (at < 0) throw new Error("The story could not be changed: This story is no longer here.")
  stories.splice(at, 1)
}

export function mockStoryExport(id: string | null, path: string): string {
  const story = id ? stories.find((s) => s.id === id) : null
  if (id && !story) throw new Error("The story could not be changed: This story is no longer here.")
  if (story && story.slots.length === 0) throw new Error("The story could not be changed: This story has no save yet, so there is nothing to share.")
  return path.toLowerCase().endsWith(".dvrstory") ? path : `${path}.dvrstory`
}

export function mockStoryPreview(path: string): StoryPreview {
  const here = { family: "vodka", port: "VODKA", build: "v0.7.3", game: GAME }
  const refused = /other-game/i.test(path) ? "game" : /broken/i.test(path) ? "damaged" : null
  return {
    refused,
    reason: refused === "game" ? "This story is from another game build, so your game cannot load it." : refused ? "This story file is damaged or was changed after it was made." : null,
    name: "Kai's story",
    family: "larp",
    port: "LarpCity",
    build: "v1.3.0",
    game: refused === "game" ? "0123456789abcdef" : GAME,
    made: now() - 86_400,
    slots: [{ name: "Slot01", display: "Chapter 4 · The Keys", modified: now() - 86_400, bytes: 1_843_200, healthy: true }],
    files: 3,
    bytes: 1_900_000,
    here,
  }
}

export function mockStoryImport(path: string, name: string): StoryInfo {
  const seen = mockStoryPreview(path)
  if (seen.refused) throw new Error(`The story could not be changed: ${seen.reason}`)
  const story: StoryInfo = { ...seen, id: String(Date.now() * 1_000_000), name: checkName(name), kind: "import", from: seen.name, played: null, made: now() }
  stories.push(story)
  return story
}

export function mockStoryPlayed(id: string) {
  const story = stories.find((s) => s.id === id)
  if (!story) throw new Error("This story is no longer here.")
  story.played = now()
}
