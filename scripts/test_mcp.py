#!/usr/bin/env python3
"""Real stdio MCP smoke test, including DFD edits and validation."""
import json,subprocess,sys
binary=sys.argv[1] if len(sys.argv)>1 else 'target/debug/erlu-dfd'
p=subprocess.Popen([binary,'mcp','--headless'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
seq=0
def rpc(method,params):
 global seq
 seq+=1
 p.stdin.write(json.dumps({'jsonrpc':'2.0','id':seq,'method':method,'params':params})+'\n');p.stdin.flush()
 while True:
  line=p.stdout.readline()
  if not line:raise RuntimeError(p.stderr.read())
  response=json.loads(line)
  if response.get('id')==seq:
   assert 'error' not in response,response
   return response['result']
def tool(name,args={}):
 return rpc('tools/call',{'name':name,'arguments':args})
try:
 rpc('initialize',{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'erlu-test','version':'1'}})
 p.stdin.write(json.dumps({'jsonrpc':'2.0','method':'notifications/initialized'})+'\n');p.stdin.flush()
 names={t['name'] for t in rpc('tools/list',{})['tools']}
 assert {'dfd_new','dfd_edit'}<=names,names
 assert 'block_create' not in names and not any(name.startswith('plugin_') for name in names),names
 assert tool('document_state')['structuredContent']['result']['document']['format']=='erlu-dfd'
 dfd=tool('dfd_new',{'title':'Fulfil order','discard':True})['structuredContent']
 assert tool('document_state')['structuredContent']['result']['document']['format']=='erlu-dfd'
 external=tool('dfd_edit',{'edit':{'operation':'node_create','kind':'external','title':'Customer','position':{'x':-70,'y':0}},'expected_revision':dfd['revision']})['structuredContent']
 incoming={'from':{'kind':'node','id':external['result']['id']},'to':{'kind':'node','id':2},'label':'Order','data':None}
 assert not tool('dfd_edit',{'edit':{'operation':'flow_create','flow':incoming}}).get('isError')
 issues=tool('validate')['structuredContent']['result']
 assert {d['code'] for d in issues}=={'dfd_missing_output','dfd_undocumented_flow'},issues
 assert tool('block_create',{'pos':{'x':0,'y':0}}).get('isError')
 print(f'MCP stdio: {len(names)} DFD tools, flow edits and validation OK')
finally:
 p.terminate()
 try:p.wait(timeout=5)
 except subprocess.TimeoutExpired:p.kill()
