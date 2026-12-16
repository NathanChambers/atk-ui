const fs = require('node:fs');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require(process.env.ATK_PLAYWRIGHT || 'playwright');

function local(file) {
  const target = fs.realpathSync(file);
  const relative = path.relative(fs.realpathSync('.'), target);
  if (relative.startsWith('..') || path.isAbsolute(relative)) throw Error('Expected a project file');
  return target;
}

function inspect({overflow, alignment}) {
  const errors = new Set();
  if (document.documentElement.scrollWidth > innerWidth) errors.add('page overflow');
  if (overflow) for (const el of document.querySelectorAll(overflow)) {
    if (el.clientWidth && el.scrollWidth > el.clientWidth + 1) errors.add('overflow ' + (el.className || el.tagName));
  }
  for (const {container, child, top, tolerance=1} of alignment) {
    let expected = top;
    const cards = document.querySelectorAll(container);
    if (!cards.length) errors.add('missing ' + container);
    for (const card of cards) {
      if (!card.clientWidth) continue;
      const image = card.querySelector(child);
      if (!image) { errors.add('missing ' + child); continue; }
      const offset = image.getBoundingClientRect().top - card.getBoundingClientRect().top - card.clientTop;
      expected ??= offset;
      if (Math.abs(offset - expected) > tolerance) errors.add(container + ' > ' + child + ' top alignment');
    }
  }
  return [...errors].sort();
}

async function run() {
  const config = JSON.parse(fs.readFileSync(local(process.argv[1]), 'utf8'));
  const {file='index.html', views=[{}], min=320, max=1440, step=1, height=900} = config;
  if (![min,max,step,height].every(Number.isSafeInteger) || min<1 || step<1 || max<min || max>8192 || height<1 || height>8192 || !Array.isArray(views) || !views.length) throw Error('Invalid viewport range or views');
  const url = pathToFileURL(local(file));
  const browser = await chromium.launch({executablePath:process.env.ATK_CHROMIUM});
  try {
    const ranges = [];
    let checked = 0;
    for (const view of views) {
      const page = await browser.newPage({offline:true, reducedMotion:'reduce', viewport:{width:min,height}});
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      url.hash = view.hash || '';
      await page.goto(url.href);
      if (view.ready) await page.waitForSelector(view.ready, {timeout:5000});
      await page.evaluate(() => document.fonts.ready);
      let last;
      for (let width=min;;width=Math.min(max,width+step)) {
        await page.setViewportSize({width,height});
        const issues = await page.evaluate(inspect, {overflow:config.overflow, alignment:view.alignment || config.alignment || []});
        issues.push(...errors);
        checked++;
        if (!issues.length) last = undefined;
        else if (last && JSON.stringify(last.issues)===JSON.stringify(issues)) last.end=width;
        else {
          const dir=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'atk-ui-'));
          const capture=path.join(dir,width+'.png');
          await page.screenshot({path:capture,animations:'disabled'});
          last={view:url.hash,start:width,end:width,issues,capture};
          ranges.push(last);
        }
        if (width===max) break;
      }
      await page.close();
    }
    console.log(JSON.stringify({checked,ranges}));
    if (ranges.length) process.exitCode=1;
  } finally { await browser.close(); }
}
run().catch(error=>{console.error(error.message); process.exitCode=1;});
