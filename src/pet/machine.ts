export type PetAnim = "idle" | "walk" | "sleepy" | "wave" | "sign" | "drag";

const rank: Record<PetAnim, number> = {
  wave: 60,
  sign: 50,
  drag: 40,
  sleepy: 30,
  walk: 10,
  idle: 0,
};

export function prefer(current: PetAnim, next: PetAnim) {
  return rank[next] >= rank[current] ? next : current;
}
