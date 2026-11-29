// Serve the built web/www directory locally. Install Playwright or supply NODE_PATH.
const {chromium,webkit,devices} = require('playwright');
const {mkdirSync} = require('node:fs');
const assert = require('node:assert/strict');

async function verify() {
  const dir = '.github/review/nest';
  mkdirSync(dir,{recursive:true});
  const url = process.env.CORVUS_WEB_URL || 'http://127.0.0.1:4785/app/';
  for (const [name,engine,options] of [['desktop',chromium,{viewport:{width:1280,height:900}}],['mobile',webkit,devices['iPhone 13']]]) {
    const browser = await engine.launch(name === 'desktop' ? {channel:'chrome'} : {});
    try {
      const page = await browser.newPage({...options,reducedMotion:'reduce'});
      await page.addInitScript(() => localStorage.setItem('corvus.tour','done'));
      await page.goto(url);
      await page.evaluate(async () => { await (await import('./app.js')).ready; });
      const input = page.locator('#input');
      const waitText = text => page.waitForFunction(s => document.querySelector('#screen').getAttribute('aria-label').includes(s),text);
      await input.fill('nest --lantern');
      await input.press('Enter');
      await waitText('I am looking for a man.');
      // Use public fixture names so screenshots never expose the host's applications.
      await page.locator('#nest-file').setInputFiles({name:'nest.txt',mimeType:'text/plain',
        buffer:Buffer.from('97.0 0.5 QEMULauncher\n8.0 1.0 harrie\n6.0 0.5 whitney\n')});
      await waitText('> QEMULauncher');
      await page.screenshot({path:dir+'/'+name+'-list.png'});
      await input.press('Enter');
      await waitText("That's me.");
      const label = await page.locator('#screen').getAttribute('aria-label');
      for (const field of ['WHAT','WHY','STOP']) assert.ok(label.includes(field));
      await page.screenshot({path:dir+'/'+name+'-detail.png'});
      for (const key of ['ArrowUp','ArrowUp','ArrowDown','ArrowDown','ArrowLeft','ArrowRight','ArrowLeft','ArrowRight','b','a']) await input.press(key);
      await waitText('MURDER MODE');
      const flock = await page.locator('#screen').getAttribute('aria-label');
      assert.equal(flock.split('(o)> ').length-1,8);
      await input.press('q');
      await page.waitForFunction(()=>document.querySelector('#screen').getAttribute('aria-label')==='Corvus OS console');
      console.log(name,'PASS: lantern, WHAT/WHY/STOP, reflection, eight crows and shell return');
    } finally {await browser.close();}
  }
}
verify().catch(error=>{console.error(error);process.exitCode=1;});
