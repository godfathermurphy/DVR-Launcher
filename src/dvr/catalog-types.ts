import type { DvrDirect } from "@/lib/types"

export interface InstallHint {
  id: string
  recipe: boolean
  blocked: string | null
  gone: boolean
  host: boolean
}

export interface Vm6Card {
  owner: string
  slug: string
  page: string
  author: string
  handle: string
  verified: boolean
  thumb: string | null
  size: number | null
  downloads: number
  followers: number
  rating: number | null
  ratings: number
  categories: string[]
  tags: string[]
  code: boolean
  builds: string[]
  published: string | null
  kind: string
}

export interface CatalogMod {
  id: string
  keys?: string[]
  name: string
  summary: string
  category: string
  kind: string
  version: string | null
  license: string | null
  repo: string
  trust: string
  checked: boolean
  adult?: boolean
  works?: string[]
  updated?: string | null
  needs?: string | null
  direct?: DvrDirect | null
  install?: InstallHint | null
  vm6?: Vm6Card | null
  deps?: string[]
}

export interface Picture {
  url: string
  thumb: string | null
}

export interface Creator {
  name: string
  handle: string | null
  bio: string | null
  projects: number | null
  followers: number | null
  joined: string | null
  verified: boolean
}

export interface Vm6Detail {
  description: string
  media: Picture[]
  changelog: string | null
  license: string | null
  builds: string[]
  versions: number | null
  creator: Creator | null
  needs: string[]
  warned: boolean
}

export interface Latest {
  tag: string
  name: string | null
  date: string | null
  notes: string
  url: string | null
  all: string | null
  size: number | null
}

export interface RepoDetail {
  page: string
  about: string | null
  readme: string | null
  raw_base: string
  page_base: string
  stars: number | null
  license: string | null
  owner: string | null
  owner_page: string | null
  avatar: string | null
  created: string | null
  pushed: string | null
  topics: string[]
  latest: Latest | null
}

export interface ModDetails {
  vm6: Vm6Detail | null
  repo: RepoDetail | null
}
