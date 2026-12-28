// The ban window loads once the page has, the build window with it, and only when it's near the screen.
addEventListener('load', () => {
  const see = new IntersectionObserver(all => { for (const { target, isIntersecting } of all) if (isIntersecting) { target.src = target.dataset.src; see.unobserve(target) } }, { rootMargin: '200px' });
  document.querySelectorAll('iframe[data-src]').forEach(f => see.observe(f));
});
