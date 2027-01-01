/* Общий автономный рейтинг: [data-rating] -> батч GET /rating/{tab}?keys=...,
   голос POST /rating/{tab}/{key}, отзыв DELETE. Куки сессии уходят same-origin. */
(() => {
	const STAR = 5;
	const empty = (el) => ({ key: el.dataset.key, avg: 0, votes: 0, my: null });
	const url = (el) => `/rating/${el.dataset.tab}/${el.dataset.key}`;

	const paint = (el, a) => {
		el._agg = a;
		el.querySelector(".rating-fill").style.width = `${(a.avg / STAR) * 100}%`;
		el.querySelector(".rating-avg").textContent = a.avg.toFixed(1);
		el.querySelector(".rating-votes").textContent = `(${a.votes})`;
		el.querySelector(".rating-my").textContent = a.my != null ? `ваша: ${a.my}` : "";
		el.querySelector(".rating-reset").hidden = a.my == null;
		el.classList.toggle("is-my", a.my != null);
	};

	const send = async (el, method, body) => {
		if (el.dataset.busy) return;
		el.dataset.busy = "1";
		try {
			const r = await fetch(url(el), {
				method,
				headers: body ? { "Content-Type": "application/json" } : {},
				body: body ? JSON.stringify(body) : undefined,
			});
			if (r.status === 401) { location.href = "/account/login"; return; }
			if (!r.ok) throw new Error((await r.json()).err || r.status);
			paint(el, await r.json());
			el.dispatchEvent(new CustomEvent("rating:updated", { bubbles: true, detail: el._agg }));
		} catch (e) {
			console.error("rating:", e);
		} finally {
			delete el.dataset.busy;
		}
	};

	const bind = (el) => {
		const fill = el.querySelector(".rating-fill");
		const buttons = el.querySelector(".rating-buttons");
		buttons.addEventListener("mouseover", (e) => {
			const b = e.target.closest("button[data-value]");
			if (b) fill.style.width = `${(b.dataset.value / STAR) * 100}%`;
		});
		buttons.addEventListener("mouseleave", () => paint(el, el._agg || empty(el)));
		buttons.addEventListener("click", (e) => {
			const b = e.target.closest("button[data-value]");
			if (b) send(el, "POST", { value: Number(b.dataset.value) });
		});
		el.querySelector(".rating-reset").addEventListener("click", () => send(el, "DELETE"));
	};

	const init = async () => {
		const groups = new Map(); // tab -> [elements]: один запрос на таблицу
		document.querySelectorAll("[data-rating]").forEach((el) => {
			if (el._init) return;
			el._init = true;
			bind(el);
			paint(el, empty(el));
			const tab = el.dataset.tab;
			if (!groups.has(tab)) groups.set(tab, []);
			groups.get(tab).push(el);
		});
		for (const [tab, els] of groups) {
			try {
				const keys = els.map((el) => el.dataset.key).join(",");
				const r = await fetch(`/rating/${tab}?keys=${encodeURIComponent(keys)}`);
				if (!r.ok) throw new Error(r.status);
				const byKey = new Map((await r.json()).map((a) => [String(a.key), a]));
				els.forEach((el) => paint(el, byKey.get(el.dataset.key) || empty(el)));
			} catch (e) {
				console.error("rating:", e);
			}
		}
	};

	document.addEventListener("DOMContentLoaded", init);
	window.Rating = { refresh: init }; // для динамически добавленных виджетов
})();