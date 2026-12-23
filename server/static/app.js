// Small behaviours on top of the server-rendered page. Everything here is
// optional: with JavaScript off, the forms and links still work.

// Lets the stylesheet know that swipe and the other behaviours are available.
document.documentElement.classList.add('js');

const addInput = () => document.getElementById('add-input');

const isTyping = (element) =>
	element instanceof HTMLElement &&
	(element.matches('input, textarea, select') || element.isContentEditable);

// Shift+L jumps to the add field; Escape leaves a field.
document.addEventListener('keydown', (event) => {
	if (event.key === 'Escape') {
		const form = event.target.closest?.('.edit-form');
		if (form) {
			cancelEdit(form);
		} else if (event.target === addInput()) {
			addInput().blur();
		}
		return;
	}

	if (event.key === 'L' && event.shiftKey && !isTyping(event.target)) {
		event.preventDefault();
		addInput()?.focus();
	}
});

// --- Inline edit: Enter or leaving the field saves, Escape cancels, and
// --- empty or unchanged text also cancels.

function cancelEdit(form) {
	if (form.dataset.closed) return;
	form.dataset.closed = 'true';
	form.querySelector('a').click();
}

function hasNewText(form) {
	const input = form.elements.text;
	const text = input.value.trim();
	return text !== '' && text !== input.defaultValue.trim();
}

// Runs before htmx sees the submit, so a pointless save never leaves the page.
document.addEventListener(
	'submit',
	(event) => {
		const form = event.target;
		if (!form.matches('.edit-form')) return;

		if (hasNewText(form)) {
			form.dataset.closed = 'true';
		} else {
			event.preventDefault();
			event.stopPropagation();
			cancelEdit(form);
		}
	},
	true
);

// A press on Save or Cancel takes focus away from the field just before the
// click arrives. Remember the press so that it is not mistaken for leaving.
document.addEventListener('pointerdown', (event) => {
	const form = event.target.closest?.('.edit-form');
	if (form && event.target !== form.elements.text) {
		form.dataset.pressing = 'true';
	}
});

document.addEventListener('focusout', (event) => {
	const form = event.target.closest?.('.edit-form');
	if (!form || form.dataset.closed) return;

	// Only the text field counts. The browser also reports a focus loss when
	// a focused button or link is removed from the page by a swap.
	if (event.target !== form.elements.text) return;

	if (form.dataset.pressing) {
		delete form.dataset.pressing;
		return;
	}

	if (hasNewText(form)) {
		form.requestSubmit();
	} else {
		cancelEdit(form);
	}
});

// --- Swipe on touch screens. Active rows: right deletes, left rephrases.
// --- Dotted rows: right completes, left re-enters. The template marks the
// --- form or link for each direction with data-swipe.

const SWIPE_THRESHOLD = 80;
const SWIPE_MAX = 150;
const SWIPE_DAMPEN = 0.6;

let swipe = null;

function resetRow(row) {
	row.style.removeProperty('--swipe');
	row.style.removeProperty('--swipe-progress');
	delete row.dataset.swiping;
}

document.addEventListener(
	'touchstart',
	(event) => {
		const row = event.target.closest?.('.task-row');
		swipe = null;

		// A row being edited does not swipe, and neither does a second finger.
		if (!row || row.querySelector('.edit-form') || event.touches.length !== 1) return;

		const touch = event.touches[0];
		row.classList.remove('is-settling');
		swipe = { row, startX: touch.clientX, startY: touch.clientY, direction: null, offset: 0 };
	},
	{ passive: true }
);

document.addEventListener(
	'touchmove',
	(event) => {
		if (!swipe) return;

		const touch = event.touches[0];
		const dx = touch.clientX - swipe.startX;
		const dy = touch.clientY - swipe.startY;

		// Wait for a clear movement, then decide once: a swipe or a scroll.
		if (!swipe.direction) {
			if (Math.abs(dx) <= 10 && Math.abs(dy) <= 10) return;
			swipe.direction = Math.abs(dx) > Math.abs(dy) ? 'horizontal' : 'vertical';
		}
		if (swipe.direction === 'vertical') return;

		const offset = Math.max(-SWIPE_MAX, Math.min(SWIPE_MAX, dx * SWIPE_DAMPEN));
		swipe.offset = offset;

		const { row } = swipe;
		row.style.setProperty('--swipe', `${offset}px`);
		row.style.setProperty('--swipe-progress', Math.min(1, Math.abs(offset) / SWIPE_THRESHOLD));
		if (offset === 0) {
			delete row.dataset.swiping;
		} else {
			row.dataset.swiping = offset > 0 ? 'right' : 'left';
		}
	},
	{ passive: true }
);

function endSwipe(act) {
	if (!swipe) return;
	const { row, offset } = swipe;
	swipe = null;
	if (offset === 0) return;

	const side = offset > 0 ? 'right' : 'left';
	const target = row.querySelector(`[data-swipe="${side}"]`);

	if (act && target && Math.abs(offset) > SWIPE_THRESHOLD) {
		// The lists are about to be replaced, so the row stays where it is.
		if (target instanceof HTMLFormElement) {
			target.requestSubmit();
		} else {
			target.click();
		}
		return;
	}

	// Not far enough: slide back, then clear the colour.
	row.classList.add('is-settling');
	row.style.setProperty('--swipe', '0px');
	row.addEventListener(
		'transitionend',
		() => {
			row.classList.remove('is-settling');
			resetRow(row);
		},
		{ once: true }
	);
}

document.addEventListener('touchend', () => endSwipe(true));
document.addEventListener('touchcancel', () => endSwipe(false));

// --- Keeping the lists fresh: another device may have changed them while
// --- this tab was in the background.

document.addEventListener('visibilitychange', () => {
	if (document.visibilityState !== 'visible') return;

	const lists = document.getElementById('lists');

	// Not on the task page, or in the middle of an edit that a refresh would discard.
	if (!lists || lists.querySelector('.edit-form') || swipe) return;

	htmx.ajax('GET', '/', { target: '#lists', swap: 'outerHTML' });
});

// When the session has ended, the server answers any request with the login
// page. Go there, rather than putting a login form where the lists were.
document.addEventListener('htmx:beforeSwap', (event) => {
	const answeredBy = new URL(event.detail.xhr.responseURL).pathname;
	if (answeredBy === '/login') {
		event.detail.shouldSwap = false;
		window.location.assign('/login');
	}
});

// --- Theme: the button flips between light and dark and remembers the
// --- choice in a cookie, which the server reads to render the next page.

document.addEventListener('click', (event) => {
	if (!event.target.closest?.('[data-theme-toggle]')) return;

	const root = document.documentElement;
	const systemIsDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
	const current = root.dataset.theme ?? (systemIsDark ? 'dark' : 'light');
	const next = current === 'dark' ? 'light' : 'dark';

	root.dataset.theme = next;
	document.cookie = `theme=${next}; Path=/; Max-Age=31536000; SameSite=Lax`;
});

// --- The user menu closes when something else is clicked.

document.addEventListener('click', (event) => {
	for (const menu of document.querySelectorAll('.user-menu[open]')) {
		if (!menu.contains(event.target)) menu.open = false;
	}
});

// --- Installable app and offline page.

if ('serviceWorker' in navigator) {
	navigator.serviceWorker.register('/service-worker.js');
}
