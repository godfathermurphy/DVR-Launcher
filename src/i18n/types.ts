export interface PluralForms {
  zero?: string
  one?: string
  two?: string
  few?: string
  many?: string
  other: string
}

export interface MessageTree {
  readonly [key: string]: string | PluralForms | MessageTree
}

export type Translation<T> = {
  [K in keyof T]: T[K] extends string ? string : T[K] extends { other: string } ? PluralForms : Translation<T[K]>
}

export type MessageKey<T> = {
  [K in keyof T & string]: T[K] extends string | { other: string } ? K : `${K}.${MessageKey<T[K]>}`
}[keyof T & string]

export type MessageAt<T, K extends string> = K extends `${infer Head}.${infer Rest}`
  ? Head extends keyof T
    ? MessageAt<T[Head], Rest>
    : never
  : K extends keyof T
    ? T[K]
    : never

type Placeholders<S> = S extends `${string}{{${infer Rest}`
  ? Placeholders<Rest>
  : S extends `${string}{${infer Name}}${infer Rest}`
    ? Name | Placeholders<Rest>
    : never

export type ParamNames<M> = M extends string
  ? Placeholders<M>
  : M extends { other: string }
    ? "count" | Placeholders<M[keyof M & ("zero" | "one" | "two" | "few" | "many" | "other")]>
    : never

export type ParamValue = string | number
