using System;
using System.Collections.Specialized;
using System.IO;

namespace eLePhant.eDonkey;

[Serializable]
public class CLogClient : StringCollection
{
	private FileStream m_File;

	private BinaryWriter m_writer;

	public CLogClient()
	{
		string path = Path.Combine(CKernel.DllDirectory, "log.txt");
		m_File = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.Read);
		m_writer = new BinaryWriter(m_File);
	}

	~CLogClient()
	{
		m_File.Close();
	}

	public void AddLog(string logstring)
	{
		m_writer.Write(DateTime.Now.ToString() + ":" + logstring + "\r\n");
	}

	public void AddLog(string logstring, uint clientID)
	{
		m_writer.Write(DateTime.Now.ToString() + ":" + clientID + " : " + logstring + "\r\n");
	}
}
