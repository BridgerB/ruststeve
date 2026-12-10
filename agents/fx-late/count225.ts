// node count225.ts <dir> <lanes>: per lane ending, kills, hunt ticks, moves, escalations
import {readFileSync,existsSync} from 'node:fs';
const [dir,nl]=[process.argv[2],+process.argv[3]];
let T={k:0,h:0,zero:0,np:0,dead:0,m:0,e48:0,e72:0,lanes:0};
for(let n=0;n<nl;n++){
 const p=`${dir}/lane-${n}/rs-l${String(n).padStart(2,'0')}-b00`;
 if(!existsSync(p+'.ledger.txt')){console.log(n,'missing');continue}
 const L=readFileSync(p+'.ledger.txt','utf8').split('\n'),C=readFileSync(p+'.case.txt','utf8');
 const end=+(C.match(/(\d+) server ticks/)?.[1]??0);
 const b=L.find(l=>l.includes('burrow built'));const bt=b?+b.trim().split(/\s+/)[0]:end;
 const c=(s:string)=>L.filter(l=>l.includes(s)).length;
 const k=c('killed ('),m=c('burrow moved'),e48=c('a new site 48+ off'),e72=c('a new site 72+ off');
 const ending=C.split('\n')[3].replace('ending: ','').slice(0,40);
 console.log(n,ending,'kills',k,'hunt',end-bt,'moves',m,'e48',e48,'e72',e72);
 T.lanes++;T.k+=k;T.h+=end-bt;T.m+=m;T.e48+=e48;T.e72+=e72;if(!k)T.zero++;if(/NoProgress/.test(ending))T.np++;if(/Death/.test(ending))T.dead++;
}
console.log(T,'kills/10k',(T.k/T.h*1e4).toFixed(3));
