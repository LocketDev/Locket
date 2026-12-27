// Riot's pictures for the matchup scenes: champion splash art and ability icons.
const lane=(()=>{
 const CDN='../img/'+DUELS.patch+'/img/',ODD={Wukong:'MonkeyKing','Nunu & Willump':'Nunu','Renata Glasc':'Renata',"Cho'Gath":'Chogath',"Kha'Zix":'Khazix',"Kai'Sa":'Kaisa',"Vel'Koz":'Velkoz',"Bel'Veth":'Belveth',LeBlanc:'Leblanc'};
 const art=c=>'../img/img/champion/centered/'+(ODD[c.name]??c.name.replace(/[^A-Za-z]/g,''))+`_${c.skin??0}.webp`,spell=a=>CDN+(a.key=='P'?'passive/':'spell/')+a.icon;
 const kept=new Map,get=u=>{u=(window.PICS??{})[u]??u;if(!kept.has(u)){const i=new Image;i.src=u;kept.set(u,i)}return kept.get(u)};
 return{art,spell,get}})();
