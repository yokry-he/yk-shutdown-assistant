export type PetAnim =
  | "idle"
  | "blink"
  | "groom"
  | "walk"
  | "happy"
  | "talk"
  | "alert"
  | "sign"
  | "yawn"
  | "sleepy"
  | "sleeping"
  | "wave"
  | "relief"
  | "drag"
  | "drop"
  | "peek";

// 设计文档 6.3：wave > alert/sign > drag/drop > sleeping > sleepy/yawn > happy/relief > walk > groom/blink > idle。
// talk 是叠加层，不参与抢占。
const rank: Record<PetAnim, number> = {
  wave: 100,
  alert: 91,
  sign: 90,
  drag: 80,
  drop: 78,
  sleeping: 70,
  yawn: 62,
  sleepy: 60,
  happy: 40,
  relief: 40,
  walk: 30,
  groom: 20,
  blink: 18,
  peek: 18,
  talk: 0,
  idle: 0,
};

export function prefer(current: PetAnim, next: PetAnim) {
  return rank[next] >= rank[current] ? next : current;
}

export function rankOf(state: PetAnim) {
  return rank[state];
}
