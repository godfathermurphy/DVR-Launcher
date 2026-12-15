export const MIN_SENSITIVITY = 0.05
export const MAX_SENSITIVITY = 10
export const SLIDER_STEPS = 200

const RANGE = Math.log(MAX_SENSITIVITY / MIN_SENSITIVITY)

export function toSlider(value: number): number {
  const clamped = Math.min(MAX_SENSITIVITY, Math.max(MIN_SENSITIVITY, Number.isFinite(value) ? value : 1))
  return Math.round((SLIDER_STEPS * Math.log(clamped / MIN_SENSITIVITY)) / RANGE)
}

export function fromSlider(position: number): number {
  const step = Math.min(SLIDER_STEPS, Math.max(0, Math.round(position)))
  const value = MIN_SENSITIVITY * Math.exp((RANGE * step) / SLIDER_STEPS)
  return Math.min(MAX_SENSITIVITY, Math.max(MIN_SENSITIVITY, Math.round(value * 100) / 100))
}

export function sensitivityText(value: number): string {
  return value.toFixed(2)
}
