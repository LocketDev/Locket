// Stands in for programs that are slow, need the internet or would touch something real: cargo, gh and tasklist.
// node stub.js <name> args... The answers come from the case's world, and every call is logged.
const fs = require('fs'), path = require('path'), file = process.env.HEXLITE_PC, world = JSON.parse(fs.readFileSync(file, 'utf8')), [, , name, ...args] = process.argv, say = args.join(' ');
fs.appendFileSync(path.join(path.dirname(file), 'log.jsonl'), JSON.stringify({ at: Date.now(), by: name, args: say }) + '\n');
const end = (text, code = 0) => { process.stdout.write(text + '\n'); process.exitCode = code };
const wait = s => new Promise(r => setTimeout(r, s * 1000));
const does = {
  async cargo() {
    if (world.broken && /^(test|build|run|check)/.test(say)) return end(world.broken, 101);
    const pic = say.match(/--snap (\S+)/);
    if (pic) { // A real picture of that screen when this PC has one, else the logo.
      const pics = world.pics, scene = say.match(/--scene (\S+)/)?.[1] || 'build', size = say.match(/--size (\S+)/)?.[1];
      const from = [`${scene}-${size}.png`, `${scene}-960x1000.png`, `${scene}.png`].map(f => path.join(pics, f)).find(f => fs.existsSync(f)) || 'assets/logo/64.png';
      fs.mkdirSync(path.dirname(pic[1]), { recursive: true }); fs.copyFileSync(from, pic[1]);
      return end(`    Finished \`dev\` profile\npicture ${pic[1]}`);
    }
    if (say.startsWith('test')) return end('running 187 tests\ntest result: ok. 187 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 2.31s');
    end('    Finished');
  },
  async gh() {
    const born = world.started, done = (Date.now() - born) / 1000 > (world.ci ?? 240), state = done ? ['completed', 'success'] : ['in_progress', ''];
    const sha = require('child_process').execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim(), run = { databaseId: 51900000001, name: 'CI', workflowName: 'CI', status: state[0], conclusion: state[1], headSha: sha, headBranch: 'master', createdAt: new Date().toISOString(), displayTitle: 'latest push', url: 'https://github.com/giocld/hexlite/actions/runs/51900000001' };
    if (say.startsWith('auth')) return end('github.com\n  ✓ Logged in');
    if (say.startsWith('run watch')) { while ((Date.now() - born) / 1000 < (world.ci ?? 240)) await wait(3); return end('✓ master CI · 51900000001\nRun CI (51900000001) completed with \'success\'') }
    if (/^run (list|view)/.test(say)) return end(say.includes('--json') ? JSON.stringify(say.startsWith('run list') ? [run] : run) : `${state[0]}\t${state[1]}\tlatest push\tCI\tmaster\tpush\t51900000001\t1m2s`);
    if (say.startsWith('pr')) return end(say.includes('--json') ? '[]' : 'no pull requests match your search');
    end('');
  },
  async tasklist() { end('Image Name                     PID Session Name        Mem Usage\n========================= ======== ================ ============\nexplorer.exe                  4120 Console               182,000 K' + (world.game ? '\nLeague of Legends.exe         4242 Console             2,912,000 K' : '') + (world.open ? '\nhexlite.exe                   4343 Console                 6,100 K' : '')) },
};
does[name]();
