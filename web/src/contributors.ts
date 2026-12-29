import { t } from "./preferences";
import { fetchContributors, publicContributors, type Contributor } from "./contributors-data";
const list = document.querySelector<HTMLElement>("#contributors-list")!;
const more = document.querySelector<HTMLButtonElement>("#contributors-more")!;
const cacheKey = "soundaven.public-contributors.v1";
let expanded = false;
function update() {
  const cards = Array.from(list.children) as HTMLElement[];
  cards.forEach((card, i) => { card.hidden = !expanded && i >= 6; });
  more.hidden = cards.length <= 6;
  more.textContent = expanded ? t("Ver menos","Show less") : t("Ver todos","Show all") + " (" + cards.length + ")";
  more.setAttribute("aria-expanded", String(expanded));
  for (const role of list.querySelectorAll<HTMLElement>("[data-dynamic-role]"))
    role.textContent = t("Colaborador","Contributor");
}
function show(people: Contributor[]) {
  for (const person of people) {
    const card = document.createElement("a");
    card.className = "contributor-card";
    card.href = "https://github.com/" + person.login;
    card.target = "_blank";
    card.rel = "noopener noreferrer";
    const image = document.createElement("img");
    image.src = person.avatar_url;
    image.alt = "";
    image.width = image.height = 56;
    image.loading = "lazy";
    image.referrerPolicy = "no-referrer";
    const info = document.createElement("span");
    const name = document.createElement("strong");
    name.textContent = person.login;
    const role = document.createElement("small");
    role.dataset.dynamicRole = "";
    info.append(name, role);
    const arrow = document.createElement("span");
    arrow.textContent = "↗";
    arrow.setAttribute("aria-hidden","true");
    card.append(image, info, arrow);
    list.append(card);
  }
  update();
}
more.onclick = () => { expanded = !expanded; update(); };
document.addEventListener("soundaven-language", update);
update();
async function load() {
  try {
    const cached = JSON.parse(sessionStorage.getItem(cacheKey) || "null");
    if (cached?.expires > Date.now() && Array.isArray(cached.people)) {
      show(publicContributors(cached.people.map((p: Contributor) => ({...p, type:"User"}))));
      return;
    }
  } catch {}
  try {
    const people = await fetchContributors();
    show(people);
    try { sessionStorage.setItem(cacheKey, JSON.stringify({people, expires: Date.now()+900000})); } catch {}
  } catch { /* Private repository or unavailable API: only the verified creator appears. */ }
}
void load();
