// Serve web/www and run with Playwright available on NODE_PATH.
const {readFileSync, mkdirSync} = require('node:fs');
const {chromium, webkit, devices} = require('playwright');
const assert = require('node:assert/strict');
const output = '.github/review/supporters';
async function main() {
  const url = process.env.CORVUS_WEB_URL || 'http://127.0.0.1:4784/app/';
  const matrix = readFileSync(process.argv[2], 'utf8');
  const sampleWidth = matrix.indexOf('\n') / 2;
  mkdirSync(output,{recursive:true});
  for (const [name,engine,options] of [['desktop',chromium,{viewport:{width:1280,height:900}}],['mobile',webkit,devices['iPhone 13']]]) {
    const browser = await engine.launch(name === 'desktop' ? {channel:'chrome'} : {});
    try {
      const page = await browser.newPage({...options, serviceWorkers:'block', reducedMotion:'reduce'});
      await page.goto(url);
      await page.evaluate(async () => { await (await import('./app.js')).ready; });
      const skip = page.locator('#tour-skip');
      if (await skip.isVisible()) await skip.click();
      if (await page.evaluate(async () => (await import('./app.js')).inDioMode())) {
        await page.locator('#input').fill('exit');
        await page.locator('#input').press('Enter');
        await page.waitForFunction(async () => !(await import('./app.js')).inDioMode());
      }
      for (const command of ['supporters','donate']) {
        await page.locator('#input').fill(command);
        await page.locator('#input').press('Enter');
        await page.screenshot({path:output+'/'+name+'-'+command+'.png',animations:'disabled'});
      }
      const sampled = await page.locator('canvas').evaluate((canvas,n) => {
        const ctx = canvas.getContext('2d');
        return Array.from({length:n},(_,y) => Array.from({length:n},(_,x) =>
          ctx.getImageData(628 + x*4 + 2,168 + y*4 + 2,1,1).data[0] < 120 ? '##' : '  ').join(''));
      }, sampleWidth);
      assert.equal(sampled.join('\n')+'\n',matrix);
      console.log(name, 'donate canvas matches every module of the serial QR');
    } finally {await browser.close();}
  }
}
main().catch(e => {console.error(e);process.exitCode=1;});
